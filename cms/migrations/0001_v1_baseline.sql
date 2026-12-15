-- OpenDash V1 Baseline Migration (squashed from historical 0001..0086 migrations).
-- Clean-break Format-2-only schema; drops obsolete import_runs.

-- Tables
CREATE TABLE admin_extensions (
  owner_kind TEXT NOT NULL CHECK (owner_kind IN ('theme','plugin')),
  owner_id TEXT NOT NULL,
  local_key TEXT NOT NULL,
  declaration_json TEXT NOT NULL CHECK (json_valid(declaration_json)),
  provider_status TEXT NOT NULL DEFAULT 'active'
    CHECK (provider_status IN ('active','inactive')),
  PRIMARY KEY (owner_kind,owner_id,local_key)
);

CREATE TABLE bootstrap (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    initialized INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE builder_block_definitions (
    block_id TEXT PRIMARY KEY NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('core', 'theme', 'plugin')),
    owner_id TEXT NOT NULL,
    provider_status TEXT NOT NULL CHECK (provider_status IN ('active', 'provider_inactive')),
    declaration_state TEXT NOT NULL CHECK (declaration_state IN ('declared', 'withdrawn')),
    schema_json TEXT NOT NULL CHECK (json_valid(schema_json)),
    template TEXT NOT NULL,
    revision_digest TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE builder_homepage (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    version INTEGER NOT NULL CHECK (version >= 1),
    document_json TEXT
);

CREATE TABLE commerce_attributes (
 id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE, labels TEXT NOT NULL CHECK(json_valid(labels)),
 unit TEXT, position INTEGER NOT NULL DEFAULT 0, filterable INTEGER NOT NULL CHECK(filterable IN (0,1)),
 kind TEXT NOT NULL CHECK(kind IN ('product','variant')), version INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE commerce_discounts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT NOT NULL COLLATE NOCASE UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('percentage', 'fixed_amount', 'free_shipping')),
    value_minor INTEGER NOT NULL CHECK (value_minor >= 0),
    min_subtotal_minor INTEGER NOT NULL DEFAULT 0 CHECK (min_subtotal_minor >= 0),
    max_uses INTEGER CHECK (max_uses IS NULL OR max_uses > 0),
    used_count INTEGER NOT NULL DEFAULT 0 CHECK (used_count >= 0),
    starts_at TEXT,
    ends_at TEXT,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    CHECK (kind != 'percentage' OR (value_minor BETWEEN 1 AND 10000))
);

CREATE TABLE commerce_shipping_zones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    countries_json TEXT NOT NULL CHECK (json_valid(countries_json) AND json_type(countries_json) = 'array'),
    position INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE contact_forms (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    schema_json TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE contact_rate_buckets (
    bucket_key TEXT PRIMARY KEY,
    count INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE contact_site_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    rate_salt TEXT NOT NULL
);

CREATE TABLE content_field_groups (
    group_id        TEXT PRIMARY KEY NOT NULL COLLATE BINARY,
    owner_kind      TEXT NOT NULL CHECK (owner_kind IN ('user', 'theme', 'plugin')),
    owner_id        TEXT,
    local_key       TEXT NOT NULL CHECK (length(local_key) BETWEEN 1 AND 64),
    title           TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 100),
    description     TEXT NOT NULL DEFAULT '',
    fields_json     TEXT NOT NULL
                    CHECK (json_valid(fields_json) AND json_type(fields_json) = 'array'),
    default_region  TEXT NOT NULL DEFAULT 'main_bottom'
                    CHECK (default_region IN ('main_top', 'main_primary', 'main_bottom', 'sidebar')),
    default_order   INTEGER NOT NULL DEFAULT 50,
    collapsible     INTEGER NOT NULL DEFAULT 1 CHECK (collapsible IN (0, 1)),
    status          TEXT NOT NULL DEFAULT 'active'
                    CHECK (status IN ('active', 'provider_inactive', 'withdrawn')),
    version         INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')), domain TEXT NOT NULL DEFAULT 'content'
    CHECK (domain IN ('content', 'term', 'options_page')), location_rules_json TEXT NOT NULL DEFAULT '[]'
    CHECK (json_valid(location_rules_json) AND json_type(location_rules_json) = 'array'), presentation_json TEXT NOT NULL DEFAULT '{}'
    CHECK (json_valid(presentation_json) AND json_type(presentation_json) = 'object'), active INTEGER NOT NULL DEFAULT 1
    CHECK (active IN (0, 1)),
    CHECK (
        (owner_kind = 'user' AND owner_id IS NULL)
        OR (owner_kind IN ('theme', 'plugin') AND owner_id IS NOT NULL AND length(owner_id) > 0)
    )
);

CREATE TABLE content_types (
    key TEXT PRIMARY KEY NOT NULL COLLATE BINARY CHECK (length(key) BETWEEN 1 AND 64),
    definition_json TEXT NOT NULL
        CHECK (json_valid(definition_json) AND json_type(definition_json) = 'object'),
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('core', 'user', 'theme', 'plugin')),
    owner_id TEXT,
    provider_status TEXT NOT NULL DEFAULT 'active'
        CHECK (provider_status IN ('active', 'provider_inactive')),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')), declaration_state TEXT NOT NULL DEFAULT 'declared'
    CHECK (declaration_state IN ('declared', 'withdrawn')), version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CHECK (
        (owner_kind IN ('core', 'user') AND owner_id IS NULL)
        OR (owner_kind IN ('theme', 'plugin') AND owner_id IS NOT NULL AND length(owner_id) > 0)
    )
);

CREATE TABLE custom_options_pages (
    page_key TEXT PRIMARY KEY NOT NULL COLLATE BINARY CHECK (length(page_key) BETWEEN 1 AND 64),
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 80),
    menu_title TEXT NOT NULL CHECK (length(menu_title) BETWEEN 1 AND 40),
    description TEXT NOT NULL DEFAULT '',
    parent_menu TEXT NOT NULL DEFAULT 'settings'
        CHECK (parent_menu IN ('content', 'appearance', 'system', 'settings', 'top_level')),
    icon_key TEXT DEFAULT NULL,
    position INTEGER DEFAULT NULL CHECK (position IS NULL OR position BETWEEN 0 AND 1000),
    min_edit_role TEXT NOT NULL DEFAULT 'admin' CHECK (min_edit_role IN ('admin', 'editor')),
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('user', 'theme', 'plugin')),
    owner_id TEXT DEFAULT NULL,
    provider_status TEXT NOT NULL DEFAULT 'active'
        CHECK (provider_status IN ('active', 'provider_inactive')),
    declaration_state TEXT NOT NULL DEFAULT 'declared'
        CHECK (declaration_state IN ('declared', 'withdrawn')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    CHECK (
        (owner_kind = 'user' AND owner_id IS NULL)
        OR (owner_kind IN ('theme', 'plugin') AND owner_id IS NOT NULL AND length(owner_id) > 0)
    )
) STRICT, WITHOUT ROWID;

CREATE TABLE customers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    email TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT NOT NULL,
    display_name TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    email_verified INTEGER NOT NULL DEFAULT 0,
    meta_json TEXT NOT NULL DEFAULT '{}',
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE import_provenance (
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id > 0),
    theme_id TEXT NOT NULL CHECK (length(theme_id) BETWEEN 1 AND 64),
    sample_key TEXT NOT NULL CHECK (length(sample_key) BETWEEN 1 AND 64),
    resource_kind TEXT NOT NULL CHECK (resource_kind IN ('pages', 'menus', 'media', 'settings')),
    object_key TEXT NOT NULL CHECK (length(object_key) BETWEEN 1 AND 128),
    revision_id TEXT NOT NULL CHECK (length(revision_id) BETWEEN 1 AND 128),
    revision_digest TEXT NOT NULL CHECK (length(revision_digest) = 64),
    target_id TEXT NOT NULL CHECK (length(target_id) BETWEEN 1 AND 128),
    target_hash TEXT NOT NULL CHECK (length(target_hash) BETWEEN 1 AND 128),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (theme_id, sample_key, resource_kind, object_key)
);

CREATE TABLE import_tombstones (
    theme_id TEXT NOT NULL CHECK (length(theme_id) BETWEEN 1 AND 64),
    sample_key TEXT NOT NULL CHECK (length(sample_key) BETWEEN 1 AND 64),
    resource_kind TEXT NOT NULL CHECK (resource_kind IN ('pages', 'menus', 'media', 'settings')),
    object_key TEXT NOT NULL CHECK (length(object_key) BETWEEN 1 AND 128),
    deleted_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (theme_id, sample_key, resource_kind, object_key)
);

CREATE TABLE installed_packages (
 kind TEXT NOT NULL CHECK(kind IN ('theme','plugin')),
 package_id TEXT NOT NULL,
 folder_slug TEXT,
 display_version TEXT NOT NULL DEFAULT '',
 source_origin TEXT NOT NULL CHECK(source_origin IN ('zip','folder','builtin')),
 manifest_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(manifest_json)),
 file_digests_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(file_digests_json)),
 blocks_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(blocks_json)),
 content_digest TEXT,
 install_generation INTEGER NOT NULL CHECK(install_generation >= 1),
 availability TEXT NOT NULL CHECK(availability IN ('ready','missing','invalid','removed')),
 last_transaction_id TEXT NOT NULL,
 error_code TEXT,
 created_at TEXT NOT NULL DEFAULT (datetime('now')),
 updated_at TEXT NOT NULL DEFAULT (datetime('now')),
 PRIMARY KEY(kind, package_id),
 UNIQUE(kind, folder_slug),
 CHECK((availability = 'removed' AND folder_slug IS NULL AND content_digest IS NULL AND manifest_json = '{}' AND file_digests_json = '{}') OR
       (availability != 'removed' AND folder_slug IS NOT NULL AND length(content_digest) = 64))
) STRICT, WITHOUT ROWID;

CREATE TABLE maintenance_generation (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    generation INTEGER NOT NULL DEFAULT 0 CHECK (generation >= 0),
    last_kind TEXT,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE manual_redirects (
    id INTEGER PRIMARY KEY,
    source_path TEXT NOT NULL COLLATE BINARY UNIQUE,
    target_url TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 301 CHECK (status_code IN (301, 302)),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    note TEXT NOT NULL DEFAULT '',
    hit_count INTEGER NOT NULL DEFAULT 0 CHECK (hit_count >= 0),
    last_hit_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE "media_assets" (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 64),
    kind TEXT NOT NULL DEFAULT 'image' CHECK (kind IN ('image', 'video')),
    filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    extension TEXT NOT NULL,
    byte_size INTEGER NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    thumb_width INTEGER,
    thumb_height INTEGER,
    duration_ms INTEGER,
    video_codec TEXT,
    audio_codec TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')), lifecycle_state TEXT NOT NULL DEFAULT 'active' CHECK (lifecycle_state IN ('active', 'deleting')), generation INTEGER NOT NULL DEFAULT 1 CHECK (generation >= 1), version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1), content_sha256 TEXT CHECK (content_sha256 IS NULL OR (length(content_sha256) = 64 AND content_sha256 GLOB '[0-9a-f]*')), variants_ready_version INTEGER NOT NULL DEFAULT 0 CHECK (variants_ready_version >= 0), updated_at TEXT, title TEXT NOT NULL DEFAULT '', alt_text TEXT NOT NULL DEFAULT '', metadata_version INTEGER NOT NULL DEFAULT 1, original_relative_path TEXT, thumbnail_relative_path TEXT,
    CHECK (
        (
            kind = 'image'
            AND mime_type IN ('image/jpeg', 'image/png', 'image/webp')
            AND extension IN ('jpg', 'png', 'webp')
            AND byte_size > 0 AND byte_size <= 8388608
            AND width BETWEEN 1 AND 6000
            AND height BETWEEN 1 AND 6000
            AND thumb_width IS NOT NULL AND thumb_width BETWEEN 1 AND 320
            AND thumb_height IS NOT NULL AND thumb_height BETWEEN 1 AND 320
            AND duration_ms IS NULL
            AND video_codec IS NULL
            AND audio_codec IS NULL
        )
        OR
        (
            kind = 'video'
            AND mime_type = 'video/mp4'
            AND extension = 'mp4'
            AND byte_size > 0 AND byte_size <= 104857600
            AND width BETWEEN 1 AND 3840
            AND height BETWEEN 1 AND 2160
            AND thumb_width IS NULL
            AND thumb_height IS NULL
            AND duration_ms IS NOT NULL AND duration_ms BETWEEN 1 AND 600000
            AND video_codec IS NOT NULL
        )
    )
);

CREATE TABLE media_delete_jobs (
    job_id TEXT PRIMARY KEY CHECK (length(job_id) = 64),
    media_id TEXT NOT NULL CHECK (length(media_id) = 64),
    generation INTEGER NOT NULL CHECK (generation >= 1),
    expected_version INTEGER NOT NULL CHECK (expected_version >= 1),
    phase TEXT NOT NULL CHECK (phase IN ('tombstoned', 'moving', 'quarantined', 'finalized')),
    original_rel_path TEXT NOT NULL,
    thumbnail_rel_path TEXT,
    quarantine_original_rel_path TEXT NOT NULL,
    quarantine_thumbnail_rel_path TEXT,
    original_moved INTEGER NOT NULL DEFAULT 0 CHECK (original_moved IN (0, 1)),
    thumbnail_moved INTEGER NOT NULL DEFAULT 0 CHECK (thumbnail_moved IN (0, 1)),
    error_code TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    completed_at TEXT
);

CREATE TABLE media_generations (
    media_id TEXT PRIMARY KEY CHECK (length(media_id) = 64),
    next_generation INTEGER NOT NULL DEFAULT 1 CHECK (next_generation >= 1)
);

CREATE TABLE media_replace_jobs (
    job_id TEXT PRIMARY KEY CHECK (length(job_id) = 64 AND job_id GLOB '[0-9a-f]*'),
    media_id TEXT NOT NULL CHECK (length(media_id) = 64 AND media_id GLOB '[0-9a-f]*'),
    expected_generation INTEGER NOT NULL CHECK (expected_generation >= 1),
    expected_version INTEGER NOT NULL CHECK (expected_version >= 1),
    new_version INTEGER NOT NULL CHECK (new_version = expected_version + 1),
    old_content_sha256 TEXT NOT NULL CHECK (length(old_content_sha256) = 64 AND old_content_sha256 GLOB '[0-9a-f]*'),
    new_content_sha256 TEXT NOT NULL CHECK (length(new_content_sha256) = 64 AND new_content_sha256 GLOB '[0-9a-f]*'),
    new_kind TEXT NOT NULL CHECK (new_kind IN ('image', 'video')),
    new_filename TEXT NOT NULL CHECK (length(new_filename) BETWEEN 1 AND 255),
    new_mime_type TEXT NOT NULL,
    new_extension TEXT NOT NULL,
    new_byte_size INTEGER NOT NULL,
    new_width INTEGER NOT NULL,
    new_height INTEGER NOT NULL,
    new_thumb_width INTEGER,
    new_thumb_height INTEGER,
    new_duration_ms INTEGER,
    new_video_codec TEXT,
    new_audio_codec TEXT,
    new_variants_json TEXT NOT NULL,
    old_canonical_rel_path TEXT NOT NULL,
    old_thumb_rel_path TEXT,
    staging_rel_dir TEXT NOT NULL,
    quarantine_rel_dir TEXT NOT NULL,
    phase TEXT NOT NULL CHECK (phase IN ('staged', 'moving_old', 'promoting_new', 'completed', 'rolled_back')),
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    purge_after TEXT,
    purged_at TEXT,
    CHECK (
        (
            new_kind = 'image'
            AND new_mime_type IN ('image/jpeg', 'image/png', 'image/webp')
            AND new_extension IN ('jpg', 'png', 'webp')
            AND new_byte_size > 0 AND new_byte_size <= 8388608
            AND new_width BETWEEN 1 AND 6000
            AND new_height BETWEEN 1 AND 6000
            AND new_thumb_width IS NOT NULL AND new_thumb_width BETWEEN 1 AND 320
            AND new_thumb_height IS NOT NULL AND new_thumb_height BETWEEN 1 AND 320
            AND new_duration_ms IS NULL
            AND new_video_codec IS NULL
            AND new_audio_codec IS NULL
        )
        OR
        (
            new_kind = 'video'
            AND new_mime_type = 'video/mp4'
            AND new_extension = 'mp4'
            AND new_byte_size > 0 AND new_byte_size <= 104857600
            AND new_width BETWEEN 1 AND 3840
            AND new_height BETWEEN 1 AND 2160
            AND new_thumb_width IS NULL
            AND new_thumb_height IS NULL
            AND new_duration_ms IS NOT NULL AND new_duration_ms BETWEEN 1 AND 600000
            AND new_video_codec IS NOT NULL
        )
    )
) STRICT, WITHOUT ROWID;

CREATE TABLE not_found_logs (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL COLLATE BINARY UNIQUE,
    hit_count INTEGER NOT NULL DEFAULT 1 CHECK (hit_count >= 1),
    first_seen_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_seen_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_referrer TEXT,
    last_user_agent TEXT
);

CREATE TABLE oauth_clients (
    client_id TEXT PRIMARY KEY,
    client_name TEXT NOT NULL CHECK (length(client_name) BETWEEN 1 AND 120),
    redirect_uris_json TEXT NOT NULL,
    token_endpoint_auth_method TEXT NOT NULL CHECK (token_endpoint_auth_method IN ('none', 'client_secret_post', 'client_secret_basic')),
    client_secret_hash TEXT,
    grant_types_json TEXT NOT NULL,
    scopes_json TEXT NOT NULL,
    created_by_ip TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    revoked_at TEXT
) STRICT;

CREATE TABLE operation_jobs (
    id TEXT PRIMARY KEY CHECK (length(id) = 64),
    kind TEXT NOT NULL CHECK (kind IN ('backup', 'restore', 'reconcile', 'purge', 'media_delete', 'media_regenerate', 'search_reindex')),
    state TEXT NOT NULL CHECK (state IN ('queued', 'running', 'succeeded', 'failed', 'cancelled', 'interrupted')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    actor_user_id TEXT,
    reason TEXT,
    summary_json TEXT,
    error_code TEXT,
    error_message TEXT,
    requested_at TEXT NOT NULL DEFAULT (datetime('now')),
    started_at TEXT,
    finished_at TEXT,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE owner_template_selections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('theme','plugin')),
    owner_id TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('page','header','footer','archive','single','taxonomy_archive')),
    scope_type_key TEXT NOT NULL DEFAULT '',
    template_selection_key TEXT NULL,
    ast_json TEXT NOT NULL CHECK (json_valid(ast_json)),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    updated_at TEXT NOT NULL,
    UNIQUE (owner_kind, owner_id, role, scope_type_key)
);

CREATE TABLE "plugin_kv" (
    owner_kind TEXT NOT NULL DEFAULT 'plugin' CHECK (owner_kind IN ('plugin', 'theme')),
    plugin_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (owner_kind, plugin_id, key)
);

CREATE TABLE "plugin_logs" (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_kind TEXT NOT NULL DEFAULT 'plugin' CHECK (owner_kind IN ('plugin', 'theme')),
    plugin_id TEXT NOT NULL,
    correlation_id TEXT NOT NULL,
    level TEXT NOT NULL,
    message TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE plugins (
    id TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    manifest_json TEXT NOT NULL,
    wasm_blob BLOB NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    last_error TEXT,
    installed_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
, active_revision_id INTEGER, revision_generation INTEGER NOT NULL DEFAULT 1, cas_version INTEGER NOT NULL DEFAULT 1, provenance_json TEXT NOT NULL DEFAULT '{}');

CREATE TABLE provider_rewrite_defaults (
    resource_kind TEXT NOT NULL CHECK (resource_kind IN ('content_type', 'taxonomy')),
    resource_key TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('plugin', 'theme')),
    owner_id TEXT NOT NULL,
    rewrite_base TEXT,
    provider_status TEXT NOT NULL DEFAULT 'active'
        CHECK (provider_status IN ('active', 'provider_inactive')),
    declaration_state TEXT NOT NULL DEFAULT 'declared'
        CHECK (declaration_state IN ('declared', 'withdrawn')),
    PRIMARY KEY (resource_kind, resource_key)
);

CREATE TABLE seo_site_state (id INTEGER PRIMARY KEY CHECK(id=1), version INTEGER NOT NULL CHECK(version>=1));

CREATE TABLE site_general_settings (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    site_title TEXT NOT NULL CHECK (length(site_title) BETWEEN 1 AND 120),
    tagline TEXT NOT NULL CHECK (length(tagline) <= 240),
    timezone TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
, cms_locale TEXT NOT NULL DEFAULT 'en'
    CHECK (length(cms_locale) BETWEEN 2 AND 35), date_format TEXT NOT NULL DEFAULT 'dmy_slash', time_format TEXT NOT NULL DEFAULT 'h24');

CREATE TABLE site_global_option_values (
    option_key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE site_global_option_version (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE site_locales (
    code TEXT PRIMARY KEY NOT NULL CHECK (
        length(code) BETWEEN 2 AND 35
        AND code = lower(code)
        AND code GLOB '[a-z]*'
        AND code NOT GLOB '*[^a-z0-9-]*'
    ),
    bcp47_tag TEXT NOT NULL CHECK (length(bcp47_tag) BETWEEN 2 AND 35 AND lower(bcp47_tag) = code),
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 80),
    direction TEXT NOT NULL DEFAULT 'ltr' CHECK (direction IN ('ltr', 'rtl')),
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    position INTEGER NOT NULL DEFAULT 0, deleted_at TEXT NULL,
    CHECK (is_default = 0 OR enabled = 1)
);

CREATE TABLE site_locales_state (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    rename_in_progress INTEGER NOT NULL DEFAULT 0 CHECK (rename_in_progress IN (0, 1))
, multilingual_enabled INTEGER NOT NULL DEFAULT 0
    CHECK (multilingual_enabled IN (0, 1)));

CREATE TABLE site_menus (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    menu_key TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    origin_provenance TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE site_permalink_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    post_structure TEXT NOT NULL DEFAULT '/content/post/%postname%',
    content_type_bases_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(content_type_bases_json)),
    taxonomy_bases_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(taxonomy_bases_json))
);

CREATE TABLE site_public_settings (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    public_origin TEXT,
    content_language TEXT NOT NULL CHECK (length(content_language) BETWEEN 1 AND 35),
    indexing_enabled INTEGER NOT NULL DEFAULT 1 CHECK (indexing_enabled IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE TABLE site_smtp_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    host TEXT NOT NULL DEFAULT '',
    port INTEGER NOT NULL DEFAULT 587 CHECK (port BETWEEN 1 AND 65535),
    tls_mode TEXT NOT NULL DEFAULT 'starttls' CHECK (tls_mode IN ('starttls', 'implicit_tls')),
    username TEXT NOT NULL DEFAULT '',
    secret_ref TEXT NULL,
    from_address TEXT NOT NULL DEFAULT '',
    recipient_address TEXT NOT NULL DEFAULT '',
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
, provider TEXT NOT NULL DEFAULT 'smtp'
    CHECK (provider IN ('smtp', 'resend', 'brevo', 'mailgun', 'sendgrid', 'postmark')), provider_config_json TEXT NOT NULL DEFAULT '{}');

CREATE TABLE site_storage_layout (
 id INTEGER PRIMARY KEY CHECK(id = 1),
 format INTEGER NOT NULL DEFAULT 2 CHECK(format = 2),
 run_id TEXT,
 phase TEXT NOT NULL DEFAULT 'idle' CHECK(phase IN ('idle','preparing','copying','cutover','verifying','cleanup_pending','complete','failed')),
 manifest_relative_path TEXT,
 manifest_sha256 TEXT,
 last_error TEXT
) STRICT, WITHOUT ROWID;

CREATE TABLE sitemap_dirty (
 scope_kind TEXT NOT NULL, scope_key TEXT NOT NULL, revision INTEGER NOT NULL,
 expansion_cursor TEXT NOT NULL DEFAULT 'null', attempts INTEGER NOT NULL DEFAULT 0,
 next_attempt_at INTEGER NOT NULL DEFAULT 0, error_code TEXT,
 created_at INTEGER NOT NULL DEFAULT (unixepoch()), PRIMARY KEY(scope_kind,scope_key)
) WITHOUT ROWID;

CREATE TABLE sitemap_index_parts (
 id INTEGER PRIMARY KEY CHECK(id BETWEEN 1 AND 200), stored_count INTEGER NOT NULL CHECK(stored_count BETWEEN 0 AND 5000),
 stored_bytes INTEGER NOT NULL CHECK(stored_bytes BETWEEN 0 AND 50331648), revision INTEGER NOT NULL DEFAULT 1,
 changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE sitemap_index_state (
 id INTEGER PRIMARY KEY CHECK(id=1), format_version INTEGER NOT NULL DEFAULT 1,
 policy_revision INTEGER NOT NULL DEFAULT 1 CHECK(typeof(policy_revision)='integer' AND policy_revision>0),
 source_revision INTEGER NOT NULL DEFAULT 1 CHECK(typeof(source_revision)='integer' AND source_revision>0),
 phase TEXT NOT NULL DEFAULT 'unbuilt' CHECK(phase IN ('unbuilt','building','ready','error')),
 enum_kind INTEGER NOT NULL DEFAULT 1, enum_cursor TEXT NOT NULL DEFAULT 'null' CHECK(json_valid(enum_cursor)),
 high_water TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(high_water)), cutoff_revision INTEGER NOT NULL DEFAULT 0,
 queue_count INTEGER NOT NULL DEFAULT 0 CHECK(queue_count>=0), overflowed INTEGER NOT NULL DEFAULT 0,
 last_completed_at TEXT, last_error_code TEXT
);

CREATE TABLE sitemap_source_versions (
 scope_kind TEXT NOT NULL, scope_key TEXT NOT NULL, revision INTEGER NOT NULL,
 PRIMARY KEY(scope_kind,scope_key)
) WITHOUT ROWID;

CREATE TABLE taxonomy_definitions (
    key TEXT PRIMARY KEY COLLATE BINARY NOT NULL,
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 100),
    hierarchical INTEGER NOT NULL DEFAULT 0 CHECK (hierarchical IN (0, 1)),
    public INTEGER NOT NULL DEFAULT 1 CHECK (public IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('core', 'user', 'theme', 'plugin')),
    owner_id TEXT,
    provider_status TEXT NOT NULL DEFAULT 'active'
        CHECK (provider_status IN ('active', 'provider_inactive')),
    declaration_state TEXT NOT NULL DEFAULT 'declared'
        CHECK (declaration_state IN ('declared', 'withdrawn')), settings_json TEXT NOT NULL DEFAULT '{}'
    CHECK (json_valid(settings_json) AND json_type(settings_json) = 'object'), rewrite_base TEXT DEFAULT NULL,
    CHECK ((owner_kind IN ('core', 'user') AND owner_id IS NULL)
           OR (owner_kind IN ('theme', 'plugin') AND owner_id IS NOT NULL AND length(owner_id) > 0))
);

CREATE TABLE template_overrides (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    target_kind TEXT NOT NULL CHECK (target_kind IN (
        'page', 'page_layout', 'single', 'single_custom', 'archive',
        'taxonomy', 'singular', 'index', 'not_found', 'search', 'part'
    )),
    canonical_target_key TEXT NOT NULL,
    base_theme_scope TEXT NOT NULL DEFAULT '',
    target_json TEXT NOT NULL CHECK (json_valid(target_json)),
    ast_json TEXT NOT NULL CHECK (json_valid(ast_json)),
    base_theme_id TEXT NULL,
    base_revision_digest TEXT NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (canonical_target_key, base_theme_scope)
);

CREATE TABLE theme_blocks (
    id TEXT PRIMARY KEY NOT NULL,
    fields_json TEXT NOT NULL,
    template TEXT NOT NULL
, content_list_template TEXT, content_single_template TEXT, compatible_block_id TEXT);

CREATE TABLE theme_media_edges (parent TEXT NOT NULL, child TEXT NOT NULL, PRIMARY KEY(parent,child)) WITHOUT ROWID;

CREATE TABLE theme_media_generation (
 id INTEGER PRIMARY KEY CHECK(id=1), theme_id TEXT NOT NULL, revision_id TEXT NOT NULL,
 digest TEXT NOT NULL, selection_version INTEGER NOT NULL, sources_json TEXT NOT NULL
);

CREATE TABLE theme_media_links (
 media_id TEXT NOT NULL, node TEXT NOT NULL, role TEXT NOT NULL, effective INTEGER NOT NULL,
 PRIMARY KEY(media_id,node,role,effective)
) WITHOUT ROWID;

CREATE TABLE theme_media_nodes (
 node TEXT PRIMARY KEY, target_kind TEXT NOT NULL, target_json TEXT NOT NULL, region TEXT NOT NULL, source_identity TEXT NOT NULL
);

CREATE TABLE theme_media_paths (node TEXT NOT NULL, root TEXT NOT NULL, PRIMARY KEY(node,root)) WITHOUT ROWID;

CREATE TABLE theme_media_patterns (pattern_id INTEGER NOT NULL,node TEXT NOT NULL, PRIMARY KEY(pattern_id,node)) WITHOUT ROWID;

CREATE TABLE "theme_option_values" (
    theme_id TEXT NOT NULL DEFAULT '',
    owner_kind TEXT NOT NULL DEFAULT 'theme'
        CHECK (owner_kind IN ('theme', 'plugin', 'theme_functions', 'options_page')),
    owner_id TEXT NOT NULL,
    option_key TEXT NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (owner_kind, owner_id, option_key)
);

CREATE TABLE "theme_option_versions" (
    theme_id TEXT NOT NULL DEFAULT '',
    owner_kind TEXT NOT NULL DEFAULT 'theme'
        CHECK (owner_kind IN ('theme', 'plugin', 'theme_functions', 'options_page')),
    owner_id TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (owner_kind, owner_id)
);

CREATE TABLE theme_packages (
    theme_id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    source_format TEXT NOT NULL DEFAULT 'v1' CHECK (source_format IN ('v1')),
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'editor')),
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
, version INTEGER NOT NULL DEFAULT 1 CHECK(version >= 1), email TEXT DEFAULT NULL, totp_enabled INTEGER NOT NULL DEFAULT 0 CHECK (totp_enabled IN (0, 1)), totp_secret_ref TEXT DEFAULT NULL, totp_pending_secret_ref TEXT DEFAULT NULL, totp_confirmed_at INTEGER DEFAULT NULL, totp_last_step INTEGER DEFAULT NULL);

CREATE TABLE admin_api_tokens (
    id TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    token_prefix TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    scopes_json TEXT NOT NULL DEFAULT '["admin"]',
    last_used_at TEXT,
    expires_at TEXT,
    revoked_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE auth_login_challenges (
    challenge_hash TEXT PRIMARY KEY NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_version INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    expires_at INTEGER NOT NULL,
    ip_address TEXT DEFAULT NULL,
    user_agent TEXT DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE TABLE builder_homepage_media (
    media_id TEXT PRIMARY KEY NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT
);

CREATE TABLE builder_homepage_video_refs (
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT,
    ref_role TEXT NOT NULL CHECK (ref_role IN ('video', 'poster')),
    PRIMARY KEY (media_id, ref_role)
);

CREATE TABLE commerce_attribute_values (
 id INTEGER PRIMARY KEY, attr_id INTEGER NOT NULL REFERENCES commerce_attributes(id),
 code TEXT NOT NULL, labels TEXT NOT NULL CHECK(json_valid(labels)), position INTEGER NOT NULL DEFAULT 0,
 color TEXT, image_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
 UNIQUE(attr_id,code), UNIQUE(attr_id,id)
);

CREATE TABLE commerce_carts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cart_token_hash TEXT NOT NULL UNIQUE,
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    coupon_code TEXT,
    currency_code TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE commerce_orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_number TEXT NOT NULL UNIQUE,
    public_lookup_token_hash TEXT NOT NULL,
    idempotency_scope_hash TEXT NOT NULL UNIQUE,
    checkout_payload_hash TEXT NOT NULL,
    locale TEXT NOT NULL DEFAULT 'en',
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    customer_email TEXT,
    customer_phone TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    shipping_address_json TEXT NOT NULL CHECK (json_valid(shipping_address_json) AND json_type(shipping_address_json) = 'object'),
    billing_address_json TEXT CHECK (billing_address_json IS NULL OR (json_valid(billing_address_json) AND json_type(billing_address_json) = 'object')),
    currency_code TEXT NOT NULL,
    subtotal_minor INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    discount_minor INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor >= 0),
    shipping_minor INTEGER NOT NULL DEFAULT 0 CHECK (shipping_minor >= 0),
    tax_minor INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    total_minor INTEGER NOT NULL CHECK (total_minor >= 0),
    coupon_code TEXT,
    shipping_method_label TEXT NOT NULL,
    payment_method TEXT NOT NULL,
    payment_status TEXT NOT NULL CHECK (payment_status IN ('unpaid', 'pending', 'paid', 'partially_refunded', 'refunded', 'failed')),
    fulfillment_status TEXT NOT NULL CHECK (fulfillment_status IN ('unfulfilled', 'processing', 'shipped', 'delivered', 'cancelled', 'returned')),
    tracking_number TEXT,
    tracking_url TEXT,
    customer_note TEXT,
    internal_note TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE commerce_shipping_rates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    zone_id INTEGER NOT NULL REFERENCES commerce_shipping_zones(id) ON DELETE CASCADE,
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
    kind TEXT NOT NULL CHECK (kind IN ('flat', 'free_over_subtotal', 'local_pickup', 'weight_tier')),
    amount_minor INTEGER NOT NULL DEFAULT 0 CHECK (amount_minor >= 0),
    min_subtotal_minor INTEGER NOT NULL DEFAULT 0 CHECK (min_subtotal_minor >= 0),
    min_weight_grams INTEGER NOT NULL DEFAULT 0 CHECK (min_weight_grams >= 0),
    max_weight_grams INTEGER CHECK (max_weight_grams IS NULL OR max_weight_grams >= min_weight_grams),
    position INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE contact_form_sheet_configs (
    form_id INTEGER PRIMARY KEY REFERENCES contact_forms(id) ON DELETE CASCADE,
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    webhook_url TEXT NOT NULL DEFAULT '',
    sheet_name TEXT NOT NULL DEFAULT '',
    secret_ref TEXT NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE contact_submissions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    form_id INTEGER NOT NULL REFERENCES contact_forms(id) ON DELETE RESTRICT,
    form_version INTEGER NOT NULL,
    schema_snapshot_json TEXT NOT NULL,
    values_json TEXT NOT NULL,
    reply_to_email TEXT,
    notification_state TEXT NOT NULL DEFAULT 'disabled'
        CHECK (notification_state IN ('pending', 'sending', 'sent', 'failed', 'unknown', 'disabled')),
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
, triage_status TEXT NOT NULL DEFAULT 'unread'
  CHECK (triage_status IN ('unread', 'read', 'spam')), sheet_sync_state TEXT NOT NULL DEFAULT 'disabled'
    CHECK (sheet_sync_state IN ('disabled', 'pending', 'sending', 'sent', 'failed', 'unknown')));

CREATE TABLE content_editor_layouts (
    type_key    TEXT PRIMARY KEY NOT NULL REFERENCES content_types(key) ON DELETE RESTRICT,
    layout_json TEXT NOT NULL
                CHECK (json_valid(layout_json) AND json_type(layout_json) = 'object'),
    version     INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_by  INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE "content_field_group_targets" (
    group_id TEXT NOT NULL REFERENCES content_field_groups(group_id) ON DELETE CASCADE,
    target_kind TEXT NOT NULL CHECK (target_kind IN ('content_type', 'taxonomy_term', 'options_page')),
    target_key TEXT NOT NULL COLLATE BINARY,
    association_state TEXT NOT NULL DEFAULT 'declared'
        CHECK (association_state IN ('declared', 'withdrawn')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (group_id, target_kind, target_key)
) STRICT, WITHOUT ROWID;

CREATE TABLE "content_type_taxonomy_eligibility" (
    content_type_key TEXT NOT NULL COLLATE BINARY REFERENCES content_types(key) ON DELETE RESTRICT,
    taxonomy_kind TEXT NOT NULL REFERENCES taxonomy_definitions(key) ON DELETE RESTRICT,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('core', 'user', 'theme', 'plugin')),
    owner_id TEXT,
    declaration_state TEXT NOT NULL DEFAULT 'declared'
        CHECK (declaration_state IN ('declared', 'withdrawn')),
    provider_status TEXT NOT NULL DEFAULT 'active'
        CHECK (provider_status IN ('active', 'provider_inactive')),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (content_type_key, taxonomy_kind),
    CHECK ((owner_kind IN ('core', 'user') AND owner_id IS NULL)
           OR (owner_kind IN ('theme', 'plugin') AND owner_id IS NOT NULL AND length(owner_id) > 0))
);

CREATE TABLE content_type_taxonomy_overrides (
    content_type_key TEXT PRIMARY KEY REFERENCES content_types(key) ON DELETE RESTRICT,
    taxonomies_json TEXT NOT NULL CHECK (json_valid(taxonomies_json)),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE customer_sessions (
    token_hash TEXT PRIMARY KEY,
    customer_id INTEGER NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    csrf_token TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE home_page (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    block_id TEXT NOT NULL REFERENCES theme_blocks(id),
    values_json TEXT NOT NULL
);

CREATE TABLE media_variants (
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE CASCADE,
    version INTEGER NOT NULL CHECK (version >= 1),
    spec TEXT NOT NULL CHECK (spec IN ('thumbnail', 'medium', 'large', 'full')),
    format TEXT NOT NULL CHECK (format IN ('jpeg', 'png', 'webp')),
    width INTEGER NOT NULL CHECK (width BETWEEN 1 AND 6000),
    height INTEGER NOT NULL CHECK (height BETWEEN 1 AND 6000),
    byte_size INTEGER NOT NULL CHECK (byte_size > 0),
    relative_path TEXT NOT NULL,
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64 AND sha256 GLOB '[0-9a-f]*'),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (media_id, version, spec, format)
) STRICT, WITHOUT ROWID;

CREATE TABLE oauth_auth_codes (
    code_hash TEXT PRIMARY KEY,
    client_id TEXT NOT NULL REFERENCES oauth_clients(client_id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    redirect_uri TEXT NOT NULL,
    scopes_json TEXT NOT NULL,
    code_challenge TEXT NOT NULL,
    resource TEXT,
    expires_at TEXT NOT NULL,
    consumed_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE oauth_tokens (
    id TEXT PRIMARY KEY,
    client_id TEXT NOT NULL REFERENCES oauth_clients(client_id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_family_id TEXT NOT NULL,
    access_token_hash TEXT NOT NULL UNIQUE,
    refresh_token_hash TEXT NOT NULL UNIQUE,
    scopes_json TEXT NOT NULL,
    resource TEXT,
    access_expires_at TEXT NOT NULL,
    refresh_expires_at TEXT NOT NULL,
    rotated_at TEXT,
    revoked_at TEXT,
    last_used_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE password_reset_tokens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at INTEGER NOT NULL,
    used_at INTEGER DEFAULT NULL,
    requested_ip TEXT DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE TABLE "permalink_route_claims" (
    path TEXT PRIMARY KEY COLLATE BINARY NOT NULL,
    target_kind TEXT NOT NULL CHECK (target_kind IN ('home', 'entry', 'term', 'archive')),
    target_id TEXT NOT NULL COLLATE BINARY,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    UNIQUE (target_kind, target_id, locale)
);

CREATE TABLE "permalink_route_redirects" (
    source_path TEXT PRIMARY KEY COLLATE BINARY NOT NULL,
    target_kind TEXT NOT NULL CHECK (target_kind IN ('home', 'entry', 'term', 'archive')),
    target_id TEXT NOT NULL COLLATE BINARY,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    origin TEXT NOT NULL DEFAULT 'canonical' CHECK (origin IN ('canonical', 'locale_swap')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE plugin_cron_runs (
    plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    job_id TEXT NOT NULL,
    last_run_at TEXT,
    next_run_at TEXT,
    last_status TEXT NOT NULL DEFAULT 'pending' CHECK (last_status IN ('pending', 'ok', 'error')),
    last_error TEXT,
    PRIMARY KEY (plugin_id, job_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE plugin_jobs (
    id TEXT PRIMARY KEY,
    plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    job_name TEXT NOT NULL,
    idempotency_key TEXT,
    payload_json TEXT NOT NULL DEFAULT '{}',
    enqueued_by_principal TEXT NOT NULL DEFAULT 'system' CHECK (enqueued_by_principal IN ('admin', 'editor', 'public', 'system')),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'succeeded', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 5 CHECK (max_attempts BETWEEN 1 AND 10),
    available_at TEXT NOT NULL,
    locked_at TEXT,
    last_error TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE plugin_revisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    plugin_id TEXT NOT NULL,
    version TEXT NOT NULL,
    revision_digest TEXT NOT NULL,
    manifest_schema INTEGER NOT NULL DEFAULT 1,
    manifest_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')), blocks_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(blocks_json)), provenance_json TEXT NOT NULL DEFAULT '{}',
    UNIQUE(plugin_id, version),
    UNIQUE(plugin_id, revision_digest),
    FOREIGN KEY (plugin_id) REFERENCES plugins(id) ON DELETE CASCADE
);

CREATE TABLE "seo_profiles" (
    scope_kind TEXT NOT NULL CHECK(scope_kind IN ('site','home','cpt_single','cpt_archive','taxonomy')),
    scope_key TEXT NOT NULL,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    title_template TEXT,
    description_template TEXT,
    include_in_sitemap INTEGER CHECK(include_in_sitemap IN (0,1)),
    robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(robots_json)),
    PRIMARY KEY(scope_kind,scope_key,locale)
) WITHOUT ROWID;

CREATE TABLE "seo_public_media_refs" (
    source_kind TEXT NOT NULL CHECK (source_kind IN ('entry_seo', 'home_seo', 'term_seo')),
    source_id INTEGER NOT NULL,
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE CASCADE,
    PRIMARY KEY (source_kind, source_id, media_id)
);

CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    csrf_token TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
, session_id TEXT NOT NULL DEFAULT '', ip_address TEXT DEFAULT NULL, user_agent TEXT DEFAULT NULL, last_seen_at INTEGER NOT NULL DEFAULT 0, mfa_setup_only INTEGER NOT NULL DEFAULT 0 CHECK (mfa_setup_only IN (0, 1)));

CREATE TABLE site_active_theme (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    block_id TEXT REFERENCES theme_blocks(id),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE TABLE site_general_settings_locales (
    locale TEXT PRIMARY KEY NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    site_title TEXT NOT NULL CHECK (length(site_title) BETWEEN 1 AND 120),
    tagline TEXT NOT NULL CHECK (length(tagline) <= 240),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE TABLE site_global_option_media_refs (
    option_key TEXT NOT NULL,
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT,
    PRIMARY KEY (option_key, media_id)
);

CREATE TABLE "site_home_seo" (
    locale TEXT PRIMARY KEY NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    title TEXT,
    description TEXT,
    og_image_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
    canonical_url TEXT,
    noindex INTEGER NOT NULL DEFAULT 0 CHECK (noindex IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
, robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(robots_json)));

CREATE TABLE site_menu_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    menu_id INTEGER NOT NULL REFERENCES site_menus(id) ON DELETE CASCADE,
    parent_id INTEGER REFERENCES site_menu_items(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    label TEXT NOT NULL,
    target_kind TEXT NOT NULL CHECK (target_kind IN ('entry', 'term', 'external')),
    target_entry_id INTEGER,
    target_term_id INTEGER,
    external_url TEXT
);

CREATE TABLE "site_menu_slot_assignments" (
    theme_id TEXT NOT NULL,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    slot_key TEXT NOT NULL,
    menu_id INTEGER NOT NULL REFERENCES site_menus(id) ON DELETE CASCADE,
    PRIMARY KEY (theme_id, locale, slot_key)
);

CREATE TABLE "site_menu_slot_versions" (
    theme_id TEXT NOT NULL,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    PRIMARY KEY (theme_id, locale)
);

CREATE TABLE "site_reading_settings" (
    locale TEXT PRIMARY KEY NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    homepage_page_id INTEGER NULL,
    posts_page_id INTEGER NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK (homepage_page_id IS NULL OR homepage_page_id > 0),
    CHECK (posts_page_id IS NULL OR posts_page_id > 0),
    CHECK (homepage_page_id IS NULL OR posts_page_id IS NULL OR homepage_page_id != posts_page_id)
);

CREATE TABLE sitemap_index_rows (
 route_kind INTEGER NOT NULL CHECK(route_kind BETWEEN 1 AND 4), entity_key TEXT NOT NULL, locale TEXT NOT NULL,
 numeric_id INTEGER NOT NULL, source_key TEXT NOT NULL, part_id INTEGER REFERENCES sitemap_index_parts(id),
 policy_revision INTEGER NOT NULL, source_digest TEXT NOT NULL, row_state TEXT NOT NULL CHECK(row_state IN ('ready','blocked')),
 error_code TEXT, blocked_at TEXT, xml_fragment TEXT, fragment_bytes INTEGER NOT NULL DEFAULT 0 CHECK(fragment_bytes BETWEEN 0 AND 524288),
 public_label TEXT, canonical_path TEXT, public_group TEXT,
 changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 PRIMARY KEY(route_kind,entity_key,locale),
 CHECK((row_state='blocked' AND xml_fragment IS NULL AND part_id IS NULL AND public_label IS NULL AND canonical_path IS NULL) OR
       (row_state='ready' AND xml_fragment IS NOT NULL AND part_id IS NOT NULL AND fragment_bytes=length(CAST(xml_fragment AS BLOB))))
) WITHOUT ROWID;

CREATE TABLE "taxonomy_terms" (
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id > 0),
    kind TEXT NOT NULL REFERENCES taxonomy_definitions(key) ON DELETE RESTRICT,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    translation_group_id TEXT NOT NULL CHECK (length(translation_group_id) BETWEEN 1 AND 80),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    slug TEXT NOT NULL CHECK (
        length(slug) BETWEEN 1 AND 64
        AND slug GLOB '[a-z]*'
        AND slug NOT GLOB '*[^a-z0-9-]*'
    ),
    parent_id INTEGER REFERENCES "taxonomy_terms"(id) ON DELETE RESTRICT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1), featured_image_media_id TEXT
    REFERENCES media_assets(id) ON DELETE RESTRICT, values_json TEXT NOT NULL DEFAULT '{}'
    CHECK (json_valid(values_json) AND json_type(values_json) = 'object'), seo_title TEXT, seo_description TEXT, seo_og_image_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL, seo_canonical_url TEXT, seo_noindex INTEGER NOT NULL DEFAULT 0
    CHECK (seo_noindex IN (0, 1)), description TEXT NOT NULL DEFAULT '', sort_order INTEGER NOT NULL DEFAULT 0, seo_robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(seo_robots_json)),
    UNIQUE (kind, locale, slug),
    UNIQUE (kind, translation_group_id, locale)
);

CREATE TABLE template_override_media_refs (
    override_id INTEGER NOT NULL REFERENCES template_overrides(id) ON DELETE CASCADE,
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT,
    ref_role TEXT NOT NULL CHECK (ref_role IN ('image', 'video', 'poster', 'file', 'any')),
    PRIMARY KEY (override_id, media_id, ref_role)
);

CREATE TABLE "theme_option_locale_values" (
    theme_id TEXT NOT NULL DEFAULT '',
    owner_kind TEXT NOT NULL DEFAULT 'theme'
        CHECK (owner_kind IN ('theme', 'options_page')),
    owner_id TEXT NOT NULL DEFAULT '',
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    option_key TEXT NOT NULL,
    value_json TEXT NOT NULL CHECK (json_valid(value_json)),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (owner_kind, owner_id, locale, option_key)
);

CREATE TABLE "theme_option_locale_versions" (
    theme_id TEXT NOT NULL DEFAULT '',
    owner_kind TEXT NOT NULL DEFAULT 'theme'
        CHECK (owner_kind IN ('theme', 'options_page')),
    owner_id TEXT NOT NULL DEFAULT '',
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (owner_kind, owner_id, locale)
);

CREATE TABLE "theme_option_media_refs" (
    theme_id TEXT NOT NULL DEFAULT '',
    owner_kind TEXT NOT NULL DEFAULT 'theme'
        CHECK (owner_kind IN ('theme', 'plugin', 'theme_functions', 'options_page')),
    owner_id TEXT NOT NULL,
    locale TEXT NOT NULL DEFAULT '',
    option_key TEXT NOT NULL,
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT,
    PRIMARY KEY (owner_kind, owner_id, locale, option_key, media_id)
);

CREATE TABLE theme_revisions (
    revision_id TEXT PRIMARY KEY NOT NULL,
    theme_id TEXT NOT NULL REFERENCES theme_packages(theme_id) ON DELETE RESTRICT,
    version TEXT NOT NULL,
    revision_digest TEXT NOT NULL UNIQUE,
    source_format TEXT NOT NULL DEFAULT 'v1' CHECK (source_format IN ('v1')),
    manifest_json TEXT NOT NULL CHECK (json_valid(manifest_json)),
    file_digests_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(file_digests_json)),
    provenance_json TEXT NOT NULL CHECK (json_valid(provenance_json)),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (theme_id, version)
);

CREATE TABLE user_totp_recovery_codes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_salt TEXT NOT NULL,
    code_hash TEXT NOT NULL,
    used_at INTEGER DEFAULT NULL,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE TABLE commerce_order_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE,
    actor_kind TEXT NOT NULL CHECK (actor_kind IN ('customer', 'admin', 'plugin', 'system')),
    actor_label TEXT NOT NULL,
    event_type TEXT NOT NULL,
    message TEXT NOT NULL,
    meta_json TEXT CHECK (meta_json IS NULL OR (json_valid(meta_json) AND json_type(meta_json) = 'object')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE commerce_payments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE,
    gateway_id TEXT NOT NULL,
    external_tx_id TEXT,
    amount_minor INTEGER NOT NULL CHECK (amount_minor >= 0),
    status TEXT NOT NULL CHECK (status IN ('pending', 'succeeded', 'failed', 'refunded')),
    raw_meta_json TEXT CHECK (raw_meta_json IS NULL OR (json_valid(raw_meta_json) AND json_type(raw_meta_json) = 'object')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (gateway_id, external_tx_id)
);

CREATE TABLE contact_notification_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    submission_id INTEGER NOT NULL REFERENCES contact_submissions(id) ON DELETE CASCADE,
    attempt_number INTEGER NOT NULL CHECK (attempt_number BETWEEN 1 AND 3),
    state TEXT NOT NULL CHECK (state IN ('pending', 'sending', 'sent', 'failed', 'unknown', 'disabled')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    transport_snapshot_json TEXT NOT NULL,
    started_at TEXT NULL,
    finished_at TEXT NULL,
    diagnostic_code TEXT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(submission_id, attempt_number)
);

CREATE TABLE contact_sheet_delivery_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    submission_id INTEGER NOT NULL REFERENCES contact_submissions(id) ON DELETE CASCADE,
    attempt_number INTEGER NOT NULL CHECK (attempt_number BETWEEN 1 AND 3),
    state TEXT NOT NULL CHECK (state IN ('pending', 'sending', 'sent', 'failed', 'unknown')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    diagnostic_code TEXT NULL,
    transport_snapshot_json TEXT NOT NULL,
    started_at TEXT NULL,
    finished_at TEXT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(submission_id, attempt_number)
);

CREATE TABLE contact_submission_dedup (
    form_id INTEGER NOT NULL REFERENCES contact_forms(id) ON DELETE CASCADE,
    nonce TEXT NOT NULL,
    payload_hash TEXT NOT NULL,
    submission_id INTEGER NOT NULL REFERENCES contact_submissions(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (form_id, nonce)
);

CREATE TABLE "content_entries" (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    content_type_key TEXT NOT NULL REFERENCES content_types(key)
        ON UPDATE RESTRICT ON DELETE RESTRICT,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    translation_group_id TEXT NOT NULL CHECK (length(translation_group_id) BETWEEN 1 AND 80),
    slug TEXT NOT NULL CHECK (length(slug) BETWEEN 1 AND 64),
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    values_json TEXT NOT NULL
        CHECK (json_valid(values_json) AND json_type(values_json) = 'object'),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    publication_status TEXT NOT NULL DEFAULT 'published'
        CHECK (publication_status IN ('draft', 'published')),
    page_layout_key TEXT NULL,
    custom_template_key TEXT NULL,
    content_mode TEXT NOT NULL DEFAULT 'editor'
        CHECK (content_mode IN ('editor', 'builder')),
    primary_category_term_id INTEGER REFERENCES "taxonomy_terms"(id) ON DELETE SET NULL,
    has_been_published INTEGER NOT NULL DEFAULT 0 CHECK (has_been_published IN (0, 1)), published_at TEXT, trashed_at TEXT DEFAULT NULL, parent_id INTEGER DEFAULT NULL REFERENCES content_entries(id) ON DELETE SET NULL, menu_order INTEGER NOT NULL DEFAULT 0, author_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    UNIQUE (content_type_key, locale, slug),
    UNIQUE (content_type_key, translation_group_id, locale)
);

CREATE TABLE sitemap_index_dependencies (
 route_kind INTEGER NOT NULL, entity_key TEXT NOT NULL, locale TEXT NOT NULL, scope_kind TEXT NOT NULL, scope_key TEXT NOT NULL,
 PRIMARY KEY(route_kind,entity_key,locale,scope_kind,scope_key),
 FOREIGN KEY(route_kind,entity_key,locale) REFERENCES sitemap_index_rows(route_kind,entity_key,locale) ON DELETE CASCADE
) WITHOUT ROWID;

CREATE TABLE term_field_media_refs (
    term_id INTEGER NOT NULL REFERENCES taxonomy_terms(id) ON DELETE CASCADE,
    locale TEXT NOT NULL DEFAULT '',
    field_key TEXT NOT NULL COLLATE BINARY,
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT,
    PRIMARY KEY (term_id, locale, field_key, media_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE theme_active_selection (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    revision_id TEXT REFERENCES theme_revisions(revision_id) ON DELETE RESTRICT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
, theme_id TEXT REFERENCES theme_packages(theme_id) ON DELETE RESTRICT);

CREATE TABLE commerce_attribute_axes (
 entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
 axis INTEGER NOT NULL CHECK(axis BETWEEN 1 AND 3), attr_id INTEGER NOT NULL REFERENCES commerce_attributes(id),
 PRIMARY KEY(entry_id,axis), UNIQUE(entry_id,attr_id)
);

CREATE TABLE commerce_product_attributes (
 entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
 attr_id INTEGER NOT NULL, value_id INTEGER NOT NULL,
 FOREIGN KEY(attr_id,value_id) REFERENCES commerce_attribute_values(attr_id,id),
 PRIMARY KEY(entry_id,attr_id,value_id)
);

CREATE TABLE commerce_product_meta (
    entry_id INTEGER PRIMARY KEY REFERENCES content_entries(id) ON DELETE CASCADE,
    product_kind TEXT NOT NULL CHECK (product_kind IN ('simple', 'variable')),
    price_min_minor INTEGER NOT NULL DEFAULT 0 CHECK (price_min_minor >= 0),
    price_max_minor INTEGER NOT NULL DEFAULT 0 CHECK (price_max_minor >= 0),
    compare_at_min_minor INTEGER CHECK (compare_at_min_minor IS NULL OR compare_at_min_minor >= 0),
    in_stock INTEGER NOT NULL DEFAULT 1 CHECK (in_stock IN (0, 1)),
    total_stock INTEGER NOT NULL DEFAULT 0 CHECK (total_stock >= 0),
    sales_count INTEGER NOT NULL DEFAULT 0 CHECK (sales_count >= 0),
    gallery_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(gallery_json) AND json_type(gallery_json) = 'array'),
    taxable INTEGER NOT NULL DEFAULT 1 CHECK (taxable IN (0, 1)),
    requires_shipping INTEGER NOT NULL DEFAULT 1 CHECK (requires_shipping IN (0, 1)),
    weight_grams INTEGER NOT NULL DEFAULT 0 CHECK (weight_grams >= 0),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE commerce_product_options (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    position INTEGER NOT NULL CHECK (position BETWEEN 0 AND 2),
    values_json TEXT NOT NULL CHECK (json_valid(values_json) AND json_type(values_json) = 'array'),
    UNIQUE (entry_id, position)
);

CREATE TABLE commerce_product_reviews (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    order_id INTEGER REFERENCES commerce_orders(id) ON DELETE SET NULL,
    rating INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 5),
    author_name TEXT NOT NULL CHECK (length(author_name) BETWEEN 1 AND 80),
    author_email TEXT,
    title TEXT NOT NULL DEFAULT '' CHECK (length(title) <= 120),
    body TEXT NOT NULL CHECK (length(body) BETWEEN 3 AND 2000),
    verified_purchase INTEGER NOT NULL DEFAULT 0 CHECK (verified_purchase IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'rejected')),
    admin_reply TEXT CHECK (admin_reply IS NULL OR length(admin_reply) <= 2000),
    admin_replied_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE commerce_variants (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    sku TEXT UNIQUE,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 180),
    option1 TEXT,
    option2 TEXT,
    option3 TEXT,
    price_minor INTEGER NOT NULL CHECK (price_minor >= 0),
    compare_at_minor INTEGER CHECK (compare_at_minor IS NULL OR compare_at_minor >= 0),
    cost_minor INTEGER CHECK (cost_minor IS NULL OR cost_minor >= 0),
    track_inventory INTEGER NOT NULL DEFAULT 1 CHECK (track_inventory IN (0, 1)),
    stock_qty INTEGER NOT NULL DEFAULT 0 CHECK (stock_qty >= 0),
    weight_grams INTEGER NOT NULL DEFAULT 0 CHECK (weight_grams >= 0),
    image_media_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    position INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE TABLE entry_autosaves (
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    content_type_key TEXT NOT NULL,
    source_surface TEXT NOT NULL CHECK (source_surface IN ('editor', 'studio')),
    base_version INTEGER NOT NULL CHECK (base_version >= 1),
    client_seq INTEGER NOT NULL DEFAULT 1 CHECK (client_seq >= 1),
    title TEXT NOT NULL DEFAULT '' CHECK (length(title) <= 200),
    content_mode TEXT NOT NULL DEFAULT 'editor' CHECK (content_mode IN ('editor', 'builder')),
    values_json TEXT NOT NULL CHECK (json_valid(values_json) AND json_type(values_json) = 'object'),
    cleared_fields_json TEXT NOT NULL DEFAULT '[]' CHECK (
        json_valid(cleared_fields_json) AND json_type(cleared_fields_json) = 'array'
    ),
    builder_document_json TEXT DEFAULT NULL CHECK (
        builder_document_json IS NULL OR (json_valid(builder_document_json) AND json_type(builder_document_json) = 'object')
    ),
    term_ids_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(term_ids_json) AND json_type(term_ids_json) = 'array'),
    primary_category_touched INTEGER NOT NULL DEFAULT 0 CHECK (primary_category_touched IN (0, 1)),
    primary_category_term_id INTEGER DEFAULT NULL,
    page_layout_touched INTEGER NOT NULL DEFAULT 0 CHECK (page_layout_touched IN (0, 1)),
    page_layout_key TEXT DEFAULT NULL,
    custom_template_touched INTEGER NOT NULL DEFAULT 0 CHECK (custom_template_touched IN (0, 1)),
    custom_template_key TEXT DEFAULT NULL,
    seo_touched INTEGER NOT NULL DEFAULT 0 CHECK (seo_touched IN (0, 1)),
    seo_json TEXT DEFAULT NULL CHECK (
        seo_json IS NULL OR (json_valid(seo_json) AND json_type(seo_json) = 'object')
    ),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')), parent_id_touched INTEGER NOT NULL DEFAULT 0
    CHECK (parent_id_touched IN (0, 1)), parent_id INTEGER DEFAULT NULL, menu_order_touched INTEGER NOT NULL DEFAULT 0
    CHECK (menu_order_touched IN (0, 1)), menu_order INTEGER DEFAULT NULL,
    PRIMARY KEY (entry_id, user_id)
);

CREATE TABLE "entry_builder_documents" (
    entry_id INTEGER PRIMARY KEY REFERENCES "content_entries"(id) ON DELETE CASCADE,
    document_json TEXT NOT NULL CHECK (json_valid(document_json)),
    updated_at TEXT NOT NULL
);

CREATE TABLE "entry_builder_media_refs" (
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    media_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE RESTRICT,
    ref_role TEXT NOT NULL CHECK (ref_role IN ('image', 'video', 'poster', 'file')),
    source_kind TEXT NOT NULL DEFAULT 'builder' CHECK (source_kind IN ('builder', 'field')),
    PRIMARY KEY (entry_id, media_id, ref_role, source_kind)
);

CREATE TABLE "entry_pattern_refs" (
    source_entry_id INTEGER NOT NULL REFERENCES "content_entries"(id) ON DELETE CASCADE,
    target_pattern_id INTEGER NOT NULL REFERENCES "content_entries"(id) ON DELETE CASCADE,
    PRIMARY KEY (source_entry_id, target_pattern_id)
);

CREATE TABLE "entry_public_paths" (
    entry_id INTEGER PRIMARY KEY REFERENCES "content_entries"(id) ON DELETE CASCADE,
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    path TEXT NOT NULL,
    UNIQUE (locale, path)
);

CREATE TABLE "entry_redirects" (
    locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT,
    source_path TEXT NOT NULL,
    entry_id INTEGER NOT NULL REFERENCES "content_entries"(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (locale, source_path)
);

CREATE TABLE entry_revisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    content_type_key TEXT NOT NULL,
    revision_number INTEGER NOT NULL CHECK (revision_number >= 1),
    content_hash TEXT NOT NULL CHECK (length(content_hash) = 64),
    source TEXT NOT NULL CHECK (
        source IN (
            'create',
            'save',
            'builder_save',
            'builder_reset',
            'quick_edit',
            'seo_save',
            'pattern_save',
            'plugin_save',
            'restore',
            'import',
            'baseline'
        )
    ),
    restored_from_revision_number INTEGER DEFAULT NULL CHECK (
        restored_from_revision_number IS NULL OR restored_from_revision_number >= 1
    ),
    author_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    author_username TEXT NOT NULL DEFAULT 'system',
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    slug TEXT NOT NULL CHECK (length(slug) BETWEEN 1 AND 64),
    content_mode TEXT NOT NULL DEFAULT 'editor' CHECK (content_mode IN ('editor', 'builder')),
    values_json TEXT NOT NULL CHECK (json_valid(values_json) AND json_type(values_json) = 'object'),
    builder_document_json TEXT DEFAULT NULL CHECK (
        builder_document_json IS NULL OR (json_valid(builder_document_json) AND json_type(builder_document_json) = 'object')
    ),
    term_ids_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(term_ids_json) AND json_type(term_ids_json) = 'array'),
    primary_category_term_id INTEGER DEFAULT NULL,
    page_layout_key TEXT DEFAULT NULL,
    custom_template_key TEXT DEFAULT NULL,
    seo_json TEXT DEFAULT NULL CHECK (
        seo_json IS NULL OR (json_valid(seo_json) AND json_type(seo_json) = 'object')
    ),
    entry_version INTEGER NOT NULL CHECK (entry_version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')), parent_id INTEGER DEFAULT NULL, menu_order INTEGER NOT NULL DEFAULT 0,
    UNIQUE (entry_id, revision_number)
);

CREATE TABLE "entry_seo" (
    entry_id INTEGER PRIMARY KEY REFERENCES "content_entries"(id) ON DELETE CASCADE,
    title TEXT,
    description TEXT,
    og_image_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
    canonical_url TEXT,
    noindex INTEGER NOT NULL DEFAULT 0 CHECK (noindex IN (0, 1))
, robots_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(robots_json)));

CREATE TABLE entry_seo_authoring (
    entry_id INTEGER PRIMARY KEY REFERENCES content_entries(id) ON DELETE CASCADE,
    focus_keywords_json TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(focus_keywords_json))
);

CREATE TABLE "entry_terms" (
    entry_id INTEGER NOT NULL REFERENCES "content_entries"(id) ON DELETE CASCADE,
    term_id INTEGER NOT NULL REFERENCES "taxonomy_terms"(id) ON DELETE RESTRICT,
    PRIMARY KEY (entry_id, term_id)
);

CREATE TABLE "plugin_entry_projections" (
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    owner_kind TEXT NOT NULL DEFAULT 'plugin' CHECK (owner_kind IN ('plugin', 'theme')),
    plugin_id TEXT NOT NULL,
    locale TEXT NOT NULL DEFAULT 'vi',
    seo_json TEXT,
    ext_json TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (entry_id, owner_kind, plugin_id)
);

CREATE TABLE seo_proposals (
    id TEXT PRIMARY KEY,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    base_entry_version INTEGER NOT NULL,
    base_settings_version INTEGER NOT NULL,
    base_context_digest TEXT NOT NULL,
    before_json TEXT NOT NULL CHECK(json_valid(before_json)),
    patch_json TEXT NOT NULL CHECK(json_valid(patch_json)),
    rationale TEXT NOT NULL,
    creator_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    creator_token_id TEXT NOT NULL,
    client_request_id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','accepted','dismissed')),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    expires_at TEXT NOT NULL,
    resolved_at TEXT,
    accepted_fields_json TEXT CHECK(accepted_fields_json IS NULL OR json_valid(accepted_fields_json))
);

CREATE TABLE commerce_cart_items (
    cart_id INTEGER NOT NULL REFERENCES commerce_carts(id) ON DELETE CASCADE,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    qty INTEGER NOT NULL CHECK (qty BETWEEN 1 AND 999),
    PRIMARY KEY (cart_id, variant_id)
) WITHOUT ROWID;

CREATE TABLE commerce_digital_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 160),
    delivery_kind TEXT NOT NULL CHECK (delivery_kind IN ('inline_blob', 'external_url')),
    filename TEXT NOT NULL CHECK (length(filename) BETWEEN 1 AND 180),
    mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
    byte_size INTEGER NOT NULL DEFAULT 0 CHECK (byte_size >= 0 AND byte_size <= 8388608),
    sha256_hex TEXT,
    external_url TEXT,
    max_downloads INTEGER CHECK (max_downloads IS NULL OR max_downloads BETWEEN 1 AND 1000),
    expires_days INTEGER CHECK (expires_days IS NULL OR expires_days BETWEEN 1 AND 3650),
    position INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    CHECK (
        (delivery_kind = 'inline_blob' AND byte_size > 0 AND sha256_hex IS NOT NULL AND external_url IS NULL)
        OR (delivery_kind = 'external_url' AND byte_size = 0 AND external_url IS NOT NULL)
    )
);

CREATE TABLE commerce_inventory_ledger (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    order_id INTEGER REFERENCES commerce_orders(id) ON DELETE SET NULL,
    delta_qty INTEGER NOT NULL,
    reason TEXT NOT NULL CHECK (reason IN ('checkout', 'cancel_restock', 'return_restock', 'admin_adjustment')),
    actor_label TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE commerce_inventory_reservations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    checkout_token TEXT NOT NULL,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    qty INTEGER NOT NULL CHECK (qty > 0),
    expires_at INTEGER NOT NULL,
    order_id INTEGER REFERENCES commerce_orders(id) ON DELETE CASCADE
);

CREATE TABLE commerce_order_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE,
    entry_id INTEGER REFERENCES content_entries(id) ON DELETE SET NULL,
    variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE SET NULL,
    product_title_snapshot TEXT NOT NULL,
    variant_title_snapshot TEXT,
    sku_snapshot TEXT,
    image_media_id_snapshot TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
    qty INTEGER NOT NULL CHECK (qty > 0),
    unit_price_minor INTEGER NOT NULL CHECK (unit_price_minor >= 0),
    line_discount_minor INTEGER NOT NULL DEFAULT 0 CHECK (line_discount_minor >= 0),
    line_tax_minor INTEGER NOT NULL DEFAULT 0 CHECK (line_tax_minor >= 0),
    line_total_minor INTEGER NOT NULL CHECK (line_total_minor >= 0)
, requires_shipping_snapshot INTEGER NOT NULL DEFAULT 1 CHECK (requires_shipping_snapshot IN (0, 1)), restocked_qty INTEGER NOT NULL DEFAULT 0 CHECK (restocked_qty >= 0));

CREATE TABLE commerce_variant_attributes (
 variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
 attr_id INTEGER NOT NULL, value_id INTEGER NOT NULL,
 FOREIGN KEY(attr_id,value_id) REFERENCES commerce_attribute_values(attr_id,id),
 PRIMARY KEY(variant_id,attr_id)
);

CREATE TABLE commerce_digital_blobs (
    file_id INTEGER PRIMARY KEY REFERENCES commerce_digital_files(id) ON DELETE CASCADE,
    payload BLOB NOT NULL CHECK (octet_length(payload) BETWEEN 1 AND 8388608)
);

CREATE TABLE commerce_download_grants (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE,
    order_item_id INTEGER NOT NULL REFERENCES commerce_order_items(id) ON DELETE CASCADE,
    digital_file_id INTEGER REFERENCES commerce_digital_files(id) ON DELETE SET NULL,
    title_snapshot TEXT NOT NULL,
    filename_snapshot TEXT NOT NULL,
    email_token_hash TEXT UNIQUE,
    max_downloads INTEGER CHECK (max_downloads IS NULL OR max_downloads >= 1),
    download_count INTEGER NOT NULL DEFAULT 0 CHECK (download_count >= 0),
    expires_at INTEGER,
    revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0, 1)),
    last_downloaded_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (order_item_id, digital_file_id)
);

-- Full-Text Search Virtual Tables
CREATE VIRTUAL TABLE entry_search_fts USING fts5(
    title,
    summary,
    body,
    terms,
    tokenize = 'unicode61 remove_diacritics 2',
    content = '',
    contentless_delete = 1
);

-- Indexes
CREATE INDEX idx_admin_api_tokens_user ON admin_api_tokens(user_id);
CREATE INDEX admin_extensions_owner_status
  ON admin_extensions (provider_status,owner_kind,owner_id);
CREATE INDEX idx_auth_login_challenges_expires
    ON auth_login_challenges(expires_at);
CREATE INDEX idx_builder_block_definitions_owner
    ON builder_block_definitions(owner_kind, owner_id, provider_status, declaration_state);
CREATE INDEX idx_commerce_carts_customer
    ON commerce_carts (customer_id) WHERE customer_id IS NOT NULL;
CREATE INDEX idx_commerce_carts_exp
    ON commerce_carts (expires_at);
CREATE INDEX idx_commerce_digital_files_entry
    ON commerce_digital_files (entry_id, position, id);
CREATE INDEX idx_commerce_download_grants_order
    ON commerce_download_grants (order_id, id);
CREATE INDEX idx_commerce_ledger_variant
    ON commerce_inventory_ledger (variant_id, id DESC);
CREATE INDEX idx_commerce_reservations_exp
    ON commerce_inventory_reservations (expires_at);
CREATE INDEX idx_commerce_reservations_variant_exp
    ON commerce_inventory_reservations (variant_id, expires_at);
CREATE INDEX idx_commerce_order_events_order
    ON commerce_order_events (order_id, created_at DESC, id DESC);
CREATE INDEX idx_commerce_order_items_order
    ON commerce_order_items (order_id, id);
CREATE INDEX idx_commerce_orders_created
    ON commerce_orders (created_at DESC, id DESC);
CREATE INDEX idx_commerce_orders_customer
    ON commerce_orders (customer_id, id DESC);
CREATE INDEX idx_commerce_orders_phone
    ON commerce_orders (customer_phone, order_number);
CREATE INDEX idx_commerce_orders_status
    ON commerce_orders (payment_status, fulfillment_status, id DESC);
CREATE INDEX idx_commerce_payments_order
    ON commerce_payments (order_id, id);
CREATE INDEX idx_cpa_value ON commerce_product_attributes(attr_id,value_id,entry_id);
CREATE INDEX idx_commerce_product_meta_price
    ON commerce_product_meta (in_stock, price_min_minor, entry_id);
CREATE INDEX idx_commerce_product_meta_sales
    ON commerce_product_meta (sales_count DESC, entry_id DESC);
CREATE INDEX idx_commerce_product_reviews_customer
    ON commerce_product_reviews (customer_id, created_at DESC);
CREATE INDEX idx_commerce_product_reviews_entry_status
    ON commerce_product_reviews (entry_id, status, created_at DESC, id DESC);
CREATE INDEX idx_commerce_shipping_rates_zone
    ON commerce_shipping_rates (zone_id, position, id);
CREATE INDEX idx_commerce_shipping_zones_pos
    ON commerce_shipping_zones (position, id);
CREATE INDEX idx_cva_value ON commerce_variant_attributes(attr_id,value_id,variant_id);
CREATE INDEX idx_commerce_variants_entry
    ON commerce_variants (entry_id, position, id);
CREATE INDEX idx_contact_notification_attempts_sub
    ON contact_notification_attempts(submission_id, attempt_number);
CREATE INDEX idx_contact_rate_buckets_expires
    ON contact_rate_buckets(expires_at);
CREATE INDEX idx_contact_submission_dedup_expires
    ON contact_submission_dedup(expires_at);
CREATE INDEX idx_contact_submissions_form_id
    ON contact_submissions(form_id, id DESC);
CREATE INDEX idx_content_entries_group ON content_entries (content_type_key, translation_group_id);
CREATE INDEX idx_content_entries_lifecycle_list
    ON content_entries (content_type_key, locale, trashed_at, publication_status, id);
CREATE INDEX idx_content_entries_parent
    ON content_entries (content_type_key, locale, parent_id, menu_order, id)
    WHERE parent_id IS NOT NULL;
CREATE INDEX idx_content_entries_primary_category ON content_entries(primary_category_term_id) WHERE primary_category_term_id IS NOT NULL;
CREATE INDEX idx_content_entries_pub_order
    ON content_entries(content_type_key, locale, publication_status, COALESCE(published_at, updated_at) DESC, id DESC)
    WHERE publication_status = 'published' AND trashed_at IS NULL;
CREATE INDEX idx_content_entries_public_builder_mode ON content_entries(content_type_key, publication_status, content_mode);
CREATE INDEX idx_content_entries_published_type_id ON content_entries (content_type_key, publication_status, id DESC);
CREATE INDEX idx_content_entries_type_id ON content_entries (content_type_key, id DESC);
CREATE INDEX idx_content_entries_type_locale_id ON content_entries (content_type_key, locale, id DESC);
CREATE INDEX idx_content_field_group_targets_target
    ON content_field_group_targets(target_kind, target_key, association_state);
CREATE UNIQUE INDEX idx_content_field_groups_owner_local
    ON content_field_groups(owner_kind, COALESCE(owner_id, ''), local_key);
CREATE INDEX idx_cnt_eligibility_owner
    ON content_type_taxonomy_eligibility (owner_kind, owner_id);
CREATE INDEX idx_content_types_owner
    ON content_types (owner_kind, owner_id);
CREATE INDEX idx_customer_sessions_customer_id ON customer_sessions(customer_id);
CREATE INDEX idx_customer_sessions_expires_at ON customer_sessions(expires_at);
CREATE INDEX idx_customers_status ON customers(status);
CREATE INDEX idx_entry_autosaves_user ON entry_autosaves (user_id, updated_at DESC);
CREATE INDEX idx_entry_builder_media_refs_media ON entry_builder_media_refs(media_id);
CREATE INDEX idx_entry_pattern_refs_target ON entry_pattern_refs(target_pattern_id);
CREATE INDEX idx_entry_redirects_entry_id ON entry_redirects (entry_id);
CREATE INDEX idx_entry_revisions_author ON entry_revisions (author_user_id, id DESC);
CREATE INDEX idx_entry_terms_term_entry ON entry_terms (term_id, entry_id);
CREATE INDEX idx_media_assets_content_sha256
    ON media_assets (content_sha256, lifecycle_state);
CREATE INDEX idx_media_assets_created ON media_assets(created_at DESC, id DESC);
CREATE INDEX idx_media_assets_kind_created ON media_assets(kind, created_at DESC, id DESC);
CREATE INDEX idx_media_assets_lifecycle_created
    ON media_assets (lifecycle_state, created_at DESC, id DESC);
CREATE UNIQUE INDEX idx_media_assets_original_path ON media_assets(original_relative_path) WHERE original_relative_path IS NOT NULL;
CREATE INDEX idx_media_assets_variants_pending
    ON media_assets (id)
    WHERE kind = 'image'
      AND lifecycle_state = 'active'
      AND variants_ready_version < version;
CREATE UNIQUE INDEX idx_media_delete_jobs_active_media
    ON media_delete_jobs (media_id)
    WHERE phase != 'finalized';
CREATE INDEX idx_media_delete_jobs_phase_created
    ON media_delete_jobs (phase, created_at DESC, job_id DESC);
CREATE INDEX idx_media_replace_jobs_phase_updated
    ON media_replace_jobs (phase, updated_at);
CREATE INDEX idx_media_replace_jobs_purge
    ON media_replace_jobs (purged_at, purge_after)
    WHERE phase IN ('completed', 'rolled_back');
CREATE UNIQUE INDEX idx_media_replace_jobs_single_active
    ON media_replace_jobs (media_id)
    WHERE phase IN ('staged', 'moving_old', 'promoting_new');
CREATE INDEX idx_not_found_logs_hit_count
    ON not_found_logs (hit_count DESC, last_seen_at DESC);
CREATE INDEX idx_not_found_logs_last_seen
    ON not_found_logs (last_seen_at DESC, id DESC);
CREATE INDEX idx_oauth_auth_codes_client ON oauth_auth_codes(client_id);
CREATE INDEX idx_oauth_tokens_client ON oauth_tokens(client_id);
CREATE INDEX idx_oauth_tokens_family ON oauth_tokens(token_family_id);
CREATE INDEX idx_operation_jobs_kind_requested
    ON operation_jobs (kind, requested_at DESC, id DESC);
CREATE UNIQUE INDEX idx_operation_jobs_single_active_heavy
    ON operation_jobs ((1))
    WHERE kind IN ('backup', 'restore', 'reconcile', 'purge', 'search_reindex')
      AND state IN ('queued', 'running');
CREATE INDEX idx_operation_jobs_state_requested
    ON operation_jobs (state, requested_at DESC, id DESC);
CREATE INDEX idx_owner_template_selections_owner
    ON owner_template_selections(owner_kind, owner_id);
CREATE INDEX idx_password_reset_tokens_expires
    ON password_reset_tokens(expires_at);
CREATE INDEX idx_password_reset_tokens_user_active
    ON password_reset_tokens(user_id, used_at, expires_at);
CREATE INDEX idx_permalink_route_claim_target ON permalink_route_claims (target_kind, target_id, locale);
CREATE INDEX idx_permalink_route_redirect_target ON permalink_route_redirects (target_kind, target_id, locale);
CREATE INDEX idx_plugin_entry_projections_plugin ON plugin_entry_projections (owner_kind, plugin_id, locale);
CREATE INDEX idx_plugin_jobs_due
    ON plugin_jobs(status, available_at, created_at);
CREATE UNIQUE INDEX idx_plugin_jobs_idempotency
    ON plugin_jobs(plugin_id, job_name, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
CREATE INDEX idx_plugin_revisions_plugin_id
    ON plugin_revisions(plugin_id, id DESC);
CREATE INDEX idx_provider_rewrite_defaults_owner
    ON provider_rewrite_defaults(owner_kind, owner_id);
CREATE INDEX idx_seo_proposals_entry_status ON seo_proposals(entry_id,status,created_at);
CREATE INDEX idx_seo_proposals_expiry ON seo_proposals(expires_at);
CREATE UNIQUE INDEX idx_seo_proposals_request ON seo_proposals(creator_token_id,client_request_id);
CREATE INDEX idx_seo_public_media_refs_media_id
    ON seo_public_media_refs (media_id);
CREATE INDEX idx_sessions_expires_at ON sessions(expires_at);
CREATE UNIQUE INDEX idx_sessions_session_id
    ON sessions(session_id)
    WHERE session_id != '';
CREATE INDEX idx_sessions_user_id ON sessions(user_id);
CREATE INDEX idx_site_global_option_media_refs_media
    ON site_global_option_media_refs(media_id);
CREATE INDEX idx_site_locales_enabled_pos ON site_locales(enabled, position, code);
CREATE UNIQUE INDEX idx_site_locales_single_default ON site_locales(is_default) WHERE is_default = 1;
CREATE INDEX idx_site_menu_items_menu_order
    ON site_menu_items (menu_id, COALESCE(parent_id, 0), position, id);
CREATE UNIQUE INDEX idx_site_menu_items_sibling_pos
    ON site_menu_items (menu_id, COALESCE(parent_id, 0), position);
CREATE UNIQUE INDEX idx_site_menus_origin_provenance
    ON site_menus (origin_provenance, menu_key)
    WHERE origin_provenance IS NOT NULL;
CREATE INDEX idx_sitemap_dirty_due ON sitemap_dirty(next_attempt_at,revision);
CREATE INDEX idx_sitemap_dependencies_source ON sitemap_index_dependencies(scope_kind,scope_key,route_kind,entity_key,locale);
CREATE INDEX idx_sitemap_rows_locale ON sitemap_index_rows(locale,route_kind,numeric_id,entity_key);
CREATE INDEX idx_sitemap_rows_part ON sitemap_index_rows(part_id,route_kind,numeric_id,entity_key,locale);
CREATE INDEX idx_sitemap_rows_status ON sitemap_index_rows(policy_revision,row_state);
CREATE INDEX idx_taxonomy_terms_featured_image_media_id
    ON taxonomy_terms(featured_image_media_id)
    WHERE featured_image_media_id IS NOT NULL;
CREATE INDEX idx_taxonomy_terms_group ON taxonomy_terms (kind, translation_group_id);
CREATE INDEX idx_taxonomy_terms_kind_locale_name_id ON taxonomy_terms (kind, locale, name COLLATE BINARY, id);
CREATE INDEX idx_taxonomy_terms_kind_name_id ON taxonomy_terms (kind, name COLLATE BINARY, id);
CREATE INDEX idx_taxonomy_terms_parent_id ON taxonomy_terms (parent_id);
CREATE INDEX idx_template_override_media_refs_media
    ON template_override_media_refs (media_id);
CREATE INDEX idx_template_overrides_kind ON template_overrides (target_kind);
CREATE INDEX idx_term_field_media_refs_media
    ON term_field_media_refs(media_id);
CREATE INDEX idx_theme_option_values_owner ON theme_option_values (owner_kind, owner_id);
CREATE INDEX idx_theme_revisions_theme_id ON theme_revisions(theme_id);
CREATE INDEX idx_user_totp_recovery_codes_user
    ON user_totp_recovery_codes(user_id, used_at);
CREATE UNIQUE INDEX idx_users_email_unique
    ON users(lower(email))
    WHERE email IS NOT NULL;

-- Views
CREATE VIEW runtime_plugin_revisions AS
 SELECT p.install_generation AS id,p.package_id AS plugin_id,p.display_version AS version,
 p.content_digest AS revision_digest,COALESCE(json_extract(p.manifest_json,'$.manifest_schema'),1) AS manifest_schema,json_remove(p.manifest_json,'$.admin_extensions') AS manifest_json,p.created_at,p.blocks_json,
 json_object('source','folder','folder_slug',p.folder_slug) AS provenance_json
 FROM installed_packages p WHERE kind='plugin' AND availability!='removed';

CREATE VIEW runtime_theme_revisions AS
 SELECT 'current:' || p.package_id || ':' || p.install_generation AS revision_id,
 p.package_id AS theme_id, p.display_version || '@folder:' || p.folder_slug AS version,
 p.content_digest AS revision_digest, 'v1' AS source_format, p.manifest_json,
 p.file_digests_json, json_object('source','folder','folder_slug',p.folder_slug) AS provenance_json, p.created_at
 FROM installed_packages p WHERE kind='theme' AND availability!='removed';

CREATE VIEW runtime_theme_selection AS
 SELECT a.id,
 (SELECT 'current:' || p.package_id || ':' || p.install_generation FROM installed_packages p WHERE p.kind='theme' AND p.package_id=a.theme_id AND p.availability!='removed') AS revision_id,
 a.version, a.theme_id FROM theme_active_selection a;

CREATE VIEW theme_media_locales AS
 SELECT g.theme_id, g.revision_id, g.digest, g.selection_version, sl.code AS locale
 FROM theme_media_generation g JOIN runtime_theme_selection a
 ON a.id=g.id AND a.revision_id=g.revision_id AND a.version=g.selection_version
 JOIN runtime_theme_revisions r ON r.revision_id=g.revision_id AND r.theme_id=g.theme_id AND r.revision_digest=g.digest
 JOIN site_locales sl ON sl.enabled=1 AND sl.deleted_at IS NULL AND
 (sl.is_default=1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id=1)=1);

-- Seed Data (emitted before triggers so initial seeds do not bump sitemap_index_state)
INSERT INTO "bootstrap" ("id", "initialized") VALUES (1, 0);
INSERT INTO "builder_homepage" ("id", "version", "document_json") VALUES (1, 1, NULL);
INSERT INTO "content_types" ("key", "definition_json", "owner_kind", "owner_id", "provider_status", "declaration_state", "version") VALUES ('post', '{"key":"post","label":"Bài viết","settings":{"public":true,"has_archive":true,"publication":"draft_publish","supports":["editor","featured_image","excerpt"],"archive_per_page":20}}', 'core', NULL, 'active', 'declared', 1);
INSERT INTO "content_types" ("key", "definition_json", "owner_kind", "owner_id", "provider_status", "declaration_state", "version") VALUES ('page', '{"key":"page","label":"Trang","settings":{"public":true,"has_archive":false,"publication":"draft_publish","supports":["editor","featured_image","builder"]}}', 'core', NULL, 'active', 'declared', 1);
INSERT INTO "content_types" ("key", "definition_json", "owner_kind", "owner_id", "provider_status", "declaration_state", "version") VALUES ('pattern', '{"key":"pattern","label":"Patterns","settings":{"public":false,"has_archive":false,"publication":"immediate","supports":["builder"],"show_in_menu":false,"exclude_from_sitemap":true,"hierarchical":false}}', 'core', NULL, 'active', 'declared', 1);
INSERT INTO "maintenance_generation" ("id", "generation", "last_kind") VALUES (1, 0, NULL);
INSERT INTO "seo_site_state" ("id", "version") VALUES (1, 1);
INSERT INTO "site_general_settings" ("id", "site_title", "tagline", "timezone", "version", "cms_locale", "date_format", "time_format") VALUES (1, 'OpenDash', '', 'UTC', 1, 'en', 'dmy_slash', 'h24');
INSERT INTO "site_global_option_version" ("id", "version") VALUES (1, 1);
INSERT INTO "site_locales" ("code", "bcp47_tag", "label", "direction", "is_default", "enabled", "position", "deleted_at") VALUES ('vi', 'vi', 'Tiếng Việt', 'ltr', 1, 1, 0, NULL);
INSERT INTO "site_locales_state" ("id", "version", "rename_in_progress", "multilingual_enabled") VALUES (1, 1, 0, 0);
INSERT INTO "site_permalink_settings" ("id", "version", "post_structure", "content_type_bases_json", "taxonomy_bases_json") VALUES (1, 1, '/%postname%', '{}', '{}');
INSERT INTO "site_public_settings" ("id", "public_origin", "content_language", "indexing_enabled", "version") VALUES (1, NULL, 'vi', 1, 1);
INSERT INTO "site_smtp_settings" ("id", "enabled", "host", "port", "tls_mode", "username", "secret_ref", "from_address", "recipient_address", "version", "provider", "provider_config_json") VALUES (1, 0, '', 587, 'starttls', '', NULL, '', '', 1, 'smtp', '{}');
INSERT INTO site_storage_layout (id, format) VALUES (1, 2);
INSERT INTO sitemap_index_state (id) VALUES (1);
INSERT INTO "taxonomy_definitions" ("key", "label", "hierarchical", "public", "version", "owner_kind", "owner_id", "provider_status", "declaration_state", "settings_json", "rewrite_base") VALUES ('category', 'Category', 1, 1, 1, 'core', NULL, 'active', 'declared', '{}', NULL);
INSERT INTO "taxonomy_definitions" ("key", "label", "hierarchical", "public", "version", "owner_kind", "owner_id", "provider_status", "declaration_state", "settings_json", "rewrite_base") VALUES ('tag', 'Tag', 0, 1, 1, 'core', NULL, 'active', 'declared', '{}', NULL);
INSERT INTO "content_type_taxonomy_eligibility" ("content_type_key", "taxonomy_kind", "owner_kind", "owner_id", "declaration_state", "provider_status") VALUES ('post', 'category', 'core', NULL, 'declared', 'active');
INSERT INTO "content_type_taxonomy_eligibility" ("content_type_key", "taxonomy_kind", "owner_kind", "owner_id", "declaration_state", "provider_status") VALUES ('post', 'tag', 'core', NULL, 'declared', 'active');
INSERT INTO "permalink_route_claims" ("path", "target_kind", "target_id", "locale") VALUES ('/', 'home', 'site', 'vi');
INSERT INTO "permalink_route_claims" ("path", "target_kind", "target_id", "locale") VALUES ('/posts', 'archive', 'post', 'vi');
INSERT INTO "site_active_theme" ("id", "block_id", "version") VALUES (1, NULL, 1);
INSERT INTO "site_general_settings_locales" ("locale", "site_title", "tagline", "version") VALUES ('vi', 'OpenDash', '', 1);
INSERT INTO "site_home_seo" ("locale", "title", "description", "og_image_id", "canonical_url", "noindex", "version", "robots_json") VALUES ('vi', NULL, NULL, NULL, NULL, 0, 1, '{}');
INSERT INTO "site_reading_settings" ("locale", "homepage_page_id", "posts_page_id", "version") VALUES ('vi', NULL, NULL, 1);
INSERT INTO "theme_active_selection" ("id", "revision_id", "version", "theme_id") VALUES (1, NULL, 1, NULL);

-- Triggers
CREATE TRIGGER sitemap_builder_block_definitions_delete AFTER DELETE ON builder_block_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_builder_block_definitions_insert AFTER INSERT ON builder_block_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_builder_block_definitions_update AFTER UPDATE ON builder_block_definitions WHEN OLD."block_id" IS NOT NEW."block_id" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."provider_status" IS NOT NEW."provider_status" OR OLD."declaration_state" IS NOT NEW."declaration_state" OR OLD."schema_json" IS NOT NEW."schema_json" OR OLD."template" IS NOT NEW."template" OR OLD."revision_digest" IS NOT NEW."revision_digest" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER content_entries_core_insert_draft
    BEFORE INSERT ON content_entries
    WHEN NEW.content_type_key IN ('post', 'page')
         AND NEW.publication_status <> 'draft'
BEGIN
    SELECT RAISE(ABORT, 'Post/Page entries must start as draft');
END;
CREATE TRIGGER content_entries_locale_guard
BEFORE UPDATE OF locale ON content_entries
WHEN OLD.locale != NEW.locale
     AND (SELECT rename_in_progress FROM site_locales_state WHERE id = 1) = 0
BEGIN
    SELECT RAISE(ABORT, 'content_entry_locale_locked')
    WHERE (SELECT COUNT(*) FROM site_locales) > 1
       OR EXISTS (SELECT 1 FROM entry_terms et JOIN taxonomy_terms t ON t.id = et.term_id WHERE et.entry_id = NEW.id AND t.locale != NEW.locale)
       OR (NEW.primary_category_term_id IS NOT NULL AND EXISTS (SELECT 1 FROM taxonomy_terms t WHERE t.id = NEW.primary_category_term_id AND t.locale != NEW.locale))
       OR EXISTS (SELECT 1 FROM site_reading_settings r WHERE (r.homepage_page_id = NEW.id OR r.posts_page_id = NEW.id) AND r.locale != NEW.locale)
       OR EXISTS (SELECT 1 FROM entry_public_paths p WHERE p.entry_id = NEW.id AND p.locale != NEW.locale)
       OR EXISTS (SELECT 1 FROM entry_redirects er WHERE er.entry_id = NEW.id AND er.locale != NEW.locale);
END;
CREATE TRIGGER content_entries_mark_has_been_published_insert
    AFTER INSERT ON content_entries
    WHEN NEW.publication_status = 'published' AND NEW.has_been_published = 0
BEGIN
    UPDATE content_entries SET has_been_published = 1 WHERE id = NEW.id;
END;
CREATE TRIGGER content_entries_mark_has_been_published_update
    AFTER UPDATE OF publication_status ON content_entries
    WHEN NEW.publication_status = 'published' AND OLD.has_been_published = 0
BEGIN
    UPDATE content_entries SET has_been_published = 1 WHERE id = NEW.id;
END;
CREATE TRIGGER content_entries_pattern_private_insert
BEFORE INSERT ON content_entries
WHEN NEW.content_type_key = 'pattern' AND NEW.publication_status != 'draft'
BEGIN
    SELECT RAISE(ABORT, 'Pattern must remain private');
END;
CREATE TRIGGER content_entries_pattern_private_update
BEFORE UPDATE OF publication_status, content_type_key ON content_entries
WHEN (NEW.content_type_key = 'pattern' AND NEW.publication_status != 'draft')
     OR (OLD.content_type_key = 'pattern' AND NEW.content_type_key != 'pattern')
BEGIN
    SELECT RAISE(ABORT, 'Pattern must remain private');
END;
CREATE TRIGGER content_entries_primary_cat_locale_insert
BEFORE INSERT ON content_entries
WHEN NEW.primary_category_term_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'primary_category_locale_mismatch')
    WHERE COALESCE((SELECT locale FROM taxonomy_terms WHERE id = NEW.primary_category_term_id), NEW.locale) != NEW.locale;
END;
CREATE TRIGGER content_entries_primary_cat_locale_update
BEFORE UPDATE OF primary_category_term_id, locale ON content_entries
WHEN NEW.primary_category_term_id IS NOT NULL
     AND (SELECT rename_in_progress FROM site_locales_state WHERE id = 1) = 0
BEGIN
    SELECT RAISE(ABORT, 'primary_category_locale_mismatch')
    WHERE COALESCE((SELECT locale FROM taxonomy_terms WHERE id = NEW.primary_category_term_id), NEW.locale) != NEW.locale;
END;
CREATE TRIGGER sitemap_content_entries_delete BEFORE DELETE ON content_entries BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_content_entries_insert AFTER INSERT ON content_entries BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_content_entries_membership_update AFTER UPDATE ON content_entries WHEN OLD.publication_status IS NOT NEW.publication_status OR OLD.trashed_at IS NOT NEW.trashed_at OR OLD.content_type_key IS NOT NEW.content_type_key OR OLD.locale IS NOT NEW.locale OR OLD.translation_group_id IS NOT NEW.translation_group_id BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=OLD.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=OLD.id UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=NEW.id UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=NEW.id UNION SELECT 'archive',json_array(OLD.content_type_key,OLD.locale) UNION SELECT 'archive',json_array(NEW.content_type_key,NEW.locale)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_content_entries_update AFTER UPDATE ON content_entries BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'pattern',CAST(OLD.id AS TEXT) WHERE OLD.content_type_key='pattern' UNION SELECT 'pattern',CAST(NEW.id AS TEXT) WHERE NEW.content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.id AND content_type_key='pattern' UNION SELECT 'translation_group',json_array(OLD.content_type_key,OLD.translation_group_id) UNION SELECT 'translation_group',json_array(NEW.content_type_key,NEW.translation_group_id) UNION SELECT 'pattern',CAST(OLD.id AS TEXT) WHERE OLD.content_type_key='pattern' UNION SELECT 'pattern',CAST(NEW.id AS TEXT) WHERE NEW.content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_content_field_group_targets_delete AFTER DELETE ON content_field_group_targets BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_group_targets_insert AFTER INSERT ON content_field_group_targets BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_group_targets_update AFTER UPDATE ON content_field_group_targets WHEN OLD."group_id" IS NOT NEW."group_id" OR OLD."target_kind" IS NOT NEW."target_kind" OR OLD."target_key" IS NOT NEW."target_key" OR OLD."association_state" IS NOT NEW."association_state" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_groups_delete AFTER DELETE ON content_field_groups BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_groups_insert AFTER INSERT ON content_field_groups BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_field_groups_update AFTER UPDATE ON content_field_groups WHEN OLD."group_id" IS NOT NEW."group_id" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."local_key" IS NOT NEW."local_key" OR OLD."title" IS NOT NEW."title" OR OLD."description" IS NOT NEW."description" OR OLD."fields_json" IS NOT NEW."fields_json" OR OLD."default_region" IS NOT NEW."default_region" OR OLD."default_order" IS NOT NEW."default_order" OR OLD."collapsible" IS NOT NEW."collapsible" OR OLD."status" IS NOT NEW."status" OR OLD."domain" IS NOT NEW."domain" OR OLD."location_rules_json" IS NOT NEW."location_rules_json" OR OLD."presentation_json" IS NOT NEW."presentation_json" OR OLD."active" IS NOT NEW."active" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_eligibility_delete AFTER DELETE ON content_type_taxonomy_eligibility BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_eligibility_insert AFTER INSERT ON content_type_taxonomy_eligibility BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_eligibility_update AFTER UPDATE ON content_type_taxonomy_eligibility WHEN OLD."content_type_key" IS NOT NEW."content_type_key" OR OLD."taxonomy_kind" IS NOT NEW."taxonomy_kind" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."declaration_state" IS NOT NEW."declaration_state" OR OLD."provider_status" IS NOT NEW."provider_status" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_overrides_delete AFTER DELETE ON content_type_taxonomy_overrides BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_overrides_insert AFTER INSERT ON content_type_taxonomy_overrides BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_type_taxonomy_overrides_update AFTER UPDATE ON content_type_taxonomy_overrides WHEN OLD."content_type_key" IS NOT NEW."content_type_key" OR OLD."taxonomies_json" IS NOT NEW."taxonomies_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_types_delete AFTER DELETE ON content_types BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_types_insert AFTER INSERT ON content_types BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_content_types_update AFTER UPDATE ON content_types WHEN OLD."key" IS NOT NEW."key" OR OLD."definition_json" IS NOT NEW."definition_json" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."provider_status" IS NOT NEW."provider_status" OR OLD."declaration_state" IS NOT NEW."declaration_state" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_entry_builder_documents_delete BEFORE DELETE ON entry_builder_documents BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_documents_insert AFTER INSERT ON entry_builder_documents BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_documents_update AFTER UPDATE ON entry_builder_documents BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_media_refs_delete BEFORE DELETE ON entry_builder_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_media_refs_insert AFTER INSERT ON entry_builder_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_builder_media_refs_update AFTER UPDATE ON entry_builder_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_pattern_refs_delete BEFORE DELETE ON entry_pattern_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_pattern_refs_insert AFTER INSERT ON entry_pattern_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_pattern_refs_update AFTER UPDATE ON entry_pattern_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.source_entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER entry_public_paths_locale_insert
BEFORE INSERT ON entry_public_paths
BEGIN
    SELECT RAISE(ABORT, 'entry_public_path_locale_mismatch')
    WHERE NEW.locale != (SELECT locale FROM content_entries WHERE id = NEW.entry_id);
END;
CREATE TRIGGER entry_public_paths_locale_update
BEFORE UPDATE OF entry_id, locale ON entry_public_paths
WHEN (SELECT rename_in_progress FROM site_locales_state WHERE id = 1) = 0
BEGIN
    SELECT RAISE(ABORT, 'entry_public_path_locale_mismatch')
    WHERE NEW.locale != (SELECT locale FROM content_entries WHERE id = NEW.entry_id);
END;
CREATE TRIGGER sitemap_entry_public_paths_delete BEFORE DELETE ON entry_public_paths BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_public_paths_insert AFTER INSERT ON entry_public_paths BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_public_paths_update AFTER UPDATE ON entry_public_paths BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER entry_redirects_locale_insert
BEFORE INSERT ON entry_redirects
BEGIN
    SELECT RAISE(ABORT, 'entry_redirect_locale_mismatch')
    WHERE NEW.locale != (SELECT locale FROM content_entries WHERE id = NEW.entry_id);
END;
CREATE TRIGGER entry_redirects_locale_update
BEFORE UPDATE OF entry_id, locale ON entry_redirects
WHEN (SELECT rename_in_progress FROM site_locales_state WHERE id = 1) = 0
BEGIN
    SELECT RAISE(ABORT, 'entry_redirect_locale_mismatch')
    WHERE NEW.locale != (SELECT locale FROM content_entries WHERE id = NEW.entry_id);
END;
CREATE TRIGGER sitemap_entry_seo_delete BEFORE DELETE ON entry_seo BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_seo_insert AFTER INSERT ON entry_seo BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_seo_update AFTER UPDATE ON entry_seo BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER entry_terms_locale_insert
BEFORE INSERT ON entry_terms
BEGIN
    SELECT RAISE(ABORT, 'entry_term_locale_mismatch')
    WHERE (SELECT locale FROM content_entries WHERE id = NEW.entry_id) != (SELECT locale FROM taxonomy_terms WHERE id = NEW.term_id);
END;
CREATE TRIGGER entry_terms_locale_update
BEFORE UPDATE ON entry_terms
WHEN (SELECT rename_in_progress FROM site_locales_state WHERE id = 1) = 0
BEGIN
    SELECT RAISE(ABORT, 'entry_term_locale_mismatch')
    WHERE (SELECT locale FROM content_entries WHERE id = NEW.entry_id) != (SELECT locale FROM taxonomy_terms WHERE id = NEW.term_id);
END;
CREATE TRIGGER sitemap_entry_terms_delete BEFORE DELETE ON entry_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_terms_insert AFTER INSERT ON entry_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_entry_terms_update AFTER UPDATE ON entry_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern' UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_installed_packages_delete AFTER DELETE ON installed_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_installed_packages_insert AFTER INSERT ON installed_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_installed_packages_update AFTER UPDATE ON installed_packages WHEN OLD."kind" IS NOT NEW."kind" OR OLD."package_id" IS NOT NEW."package_id" OR OLD."folder_slug" IS NOT NEW."folder_slug" OR OLD."display_version" IS NOT NEW."display_version" OR OLD."source_origin" IS NOT NEW."source_origin" OR OLD."manifest_json" IS NOT NEW."manifest_json" OR OLD."file_digests_json" IS NOT NEW."file_digests_json" OR OLD."blocks_json" IS NOT NEW."blocks_json" OR OLD."content_digest" IS NOT NEW."content_digest" OR OLD."install_generation" IS NOT NEW."install_generation" OR OLD."availability" IS NOT NEW."availability" OR OLD."error_code" IS NOT NEW."error_code" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_media_assets_delete BEFORE DELETE ON media_assets BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_assets_insert AFTER INSERT ON media_assets BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_assets_update AFTER UPDATE ON media_assets BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.id AS skey UNION SELECT 'media' AS kind,NEW.id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_generations_delete BEFORE DELETE ON media_generations BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_generations_insert AFTER INSERT ON media_generations BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_media_generations_update AFTER UPDATE ON media_generations BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'media' AS kind,OLD.media_id AS skey UNION SELECT 'media' AS kind,NEW.media_id AS skey) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_permalink_route_claims_delete BEFORE DELETE ON permalink_route_claims BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_permalink_route_claims_insert AFTER INSERT ON permalink_route_claims BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_permalink_route_claims_update AFTER UPDATE ON permalink_route_claims BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive' UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(CAST(OLD.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(OLD.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(OLD.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE OLD.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN OLD.target_kind='term' THEN CAST(OLD.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(OLD.target_id,OLD.locale) WHERE OLD.target_kind='archive' UNION SELECT 'entry' AS kind,CAST(CAST(NEW.target_id AS INTEGER) AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'archive',json_array(content_type_key,locale) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=CAST(NEW.target_id AS INTEGER) AND content_type_key='pattern' UNION SELECT 'term',CAST(t.id AS TEXT) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'term_group',json_array(t.kind,t.translation_group_id) FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=CAST(NEW.target_id AS INTEGER) UNION SELECT 'global_policy','' WHERE NEW.target_kind NOT IN ('entry','term','archive') UNION SELECT 'term' AS kind,CAST(CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=CASE WHEN NEW.target_kind='term' THEN CAST(NEW.target_id AS INTEGER) ELSE -1 END UNION SELECT 'archive',json_array(NEW.target_id,NEW.locale) WHERE NEW.target_kind='archive') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_plugin_entry_projections_delete BEFORE DELETE ON plugin_entry_projections BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_plugin_entry_projections_insert AFTER INSERT ON plugin_entry_projections BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_plugin_entry_projections_update AFTER UPDATE ON plugin_entry_projections BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.entry_id AND content_type_key='pattern' UNION SELECT 'entry' AS kind,CAST(NEW.entry_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.entry_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.entry_id AND content_type_key='pattern') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_plugins_delete AFTER DELETE ON plugins BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_plugins_insert AFTER INSERT ON plugins BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_plugins_update AFTER UPDATE ON plugins WHEN OLD."id" IS NOT NEW."id" OR OLD."name" IS NOT NEW."name" OR OLD."description" IS NOT NEW."description" OR OLD."manifest_json" IS NOT NEW."manifest_json" OR OLD."wasm_blob" IS NOT NEW."wasm_blob" OR OLD."enabled" IS NOT NEW."enabled" OR OLD."last_error" IS NOT NEW."last_error" OR OLD."installed_at" IS NOT NEW."installed_at" OR OLD."active_revision_id" IS NOT NEW."active_revision_id" OR OLD."revision_generation" IS NOT NEW."revision_generation" OR OLD."cas_version" IS NOT NEW."cas_version" OR OLD."provenance_json" IS NOT NEW."provenance_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_delete AFTER DELETE ON seo_profiles BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_insert AFTER INSERT ON seo_profiles BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_profiles_update AFTER UPDATE ON seo_profiles WHEN OLD."scope_kind" IS NOT NEW."scope_kind" OR OLD."scope_key" IS NOT NEW."scope_key" OR OLD."locale" IS NOT NEW."locale" OR OLD."title_template" IS NOT NEW."title_template" OR OLD."description_template" IS NOT NEW."description_template" OR OLD."include_in_sitemap" IS NOT NEW."include_in_sitemap" OR OLD."robots_json" IS NOT NEW."robots_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_seo_public_media_refs_delete BEFORE DELETE ON seo_public_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_seo_public_media_refs_insert AFTER INSERT ON seo_public_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_seo_public_media_refs_update AFTER UPDATE ON seo_public_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo' UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'entry' AS kind,CAST(OLD.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=OLD.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=OLD.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE OLD.source_kind!='entry_seo' UNION SELECT 'entry' AS kind,CAST(NEW.source_id AS TEXT) AS skey UNION SELECT 'translation_group',json_array(content_type_key,translation_group_id) FROM content_entries WHERE id=NEW.source_id UNION SELECT 'pattern',CAST(id AS TEXT) FROM content_entries WHERE id=NEW.source_id AND content_type_key='pattern' UNION SELECT 'global_policy','' WHERE NEW.source_kind!='entry_seo') WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_site_active_theme_delete AFTER DELETE ON site_active_theme BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_active_theme_insert AFTER INSERT ON site_active_theme BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_active_theme_update AFTER UPDATE ON site_active_theme WHEN OLD."id" IS NOT NEW."id" OR OLD."block_id" IS NOT NEW."block_id" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_home_seo_delete AFTER DELETE ON site_home_seo BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_home_seo_insert AFTER INSERT ON site_home_seo BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_home_seo_update AFTER UPDATE ON site_home_seo WHEN OLD."locale" IS NOT NEW."locale" OR OLD."title" IS NOT NEW."title" OR OLD."description" IS NOT NEW."description" OR OLD."og_image_id" IS NOT NEW."og_image_id" OR OLD."canonical_url" IS NOT NEW."canonical_url" OR OLD."noindex" IS NOT NEW."noindex" OR OLD."robots_json" IS NOT NEW."robots_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_delete AFTER DELETE ON site_locales BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_insert AFTER INSERT ON site_locales BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_update AFTER UPDATE ON site_locales WHEN OLD."code" IS NOT NEW."code" OR OLD."bcp47_tag" IS NOT NEW."bcp47_tag" OR OLD."label" IS NOT NEW."label" OR OLD."direction" IS NOT NEW."direction" OR OLD."is_default" IS NOT NEW."is_default" OR OLD."enabled" IS NOT NEW."enabled" OR OLD."position" IS NOT NEW."position" OR OLD."deleted_at" IS NOT NEW."deleted_at" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_state_delete AFTER DELETE ON site_locales_state BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_state_insert AFTER INSERT ON site_locales_state BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_locales_state_update AFTER UPDATE ON site_locales_state WHEN OLD."id" IS NOT NEW."id" OR OLD."rename_in_progress" IS NOT NEW."rename_in_progress" OR OLD."multilingual_enabled" IS NOT NEW."multilingual_enabled" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_permalink_settings_delete AFTER DELETE ON site_permalink_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_permalink_settings_insert AFTER INSERT ON site_permalink_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_permalink_settings_update AFTER UPDATE ON site_permalink_settings WHEN OLD."id" IS NOT NEW."id" OR OLD."post_structure" IS NOT NEW."post_structure" OR OLD."content_type_bases_json" IS NOT NEW."content_type_bases_json" OR OLD."taxonomy_bases_json" IS NOT NEW."taxonomy_bases_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_public_settings_delete AFTER DELETE ON site_public_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_public_settings_insert AFTER INSERT ON site_public_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_public_settings_update AFTER UPDATE ON site_public_settings WHEN OLD."id" IS NOT NEW."id" OR OLD."public_origin" IS NOT NEW."public_origin" OR OLD."content_language" IS NOT NEW."content_language" OR OLD."indexing_enabled" IS NOT NEW."indexing_enabled" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_reading_settings_delete AFTER DELETE ON site_reading_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_reading_settings_insert AFTER INSERT ON site_reading_settings BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_reading_settings_update AFTER UPDATE ON site_reading_settings WHEN OLD."locale" IS NOT NEW."locale" OR OLD."homepage_page_id" IS NOT NEW."homepage_page_id" OR OLD."posts_page_id" IS NOT NEW."posts_page_id" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_storage_layout_delete AFTER DELETE ON site_storage_layout BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_storage_layout_insert AFTER INSERT ON site_storage_layout BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_site_storage_layout_update AFTER UPDATE ON site_storage_layout WHEN OLD."id" IS NOT NEW."id" OR OLD."format" IS NOT NEW."format" OR OLD."run_id" IS NOT NEW."run_id" OR OLD."phase" IS NOT NEW."phase" OR OLD."manifest_relative_path" IS NOT NEW."manifest_relative_path" OR OLD."manifest_sha256" IS NOT NEW."manifest_sha256" OR OLD."last_error" IS NOT NEW."last_error" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_queue_delete AFTER DELETE ON sitemap_dirty BEGIN
 UPDATE sitemap_index_state SET queue_count=queue_count-1 WHERE id=1;
END;
CREATE TRIGGER sitemap_queue_insert AFTER INSERT ON sitemap_dirty BEGIN
 UPDATE sitemap_index_state SET queue_count=queue_count+1 WHERE id=1;
END;
CREATE TRIGGER sitemap_queue_overflow AFTER UPDATE OF queue_count ON sitemap_index_state WHEN NEW.queue_count>100000 BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,phase='unbuilt' WHERE id=1;
 DELETE FROM sitemap_dirty;
END;
CREATE TRIGGER sitemap_taxonomy_definitions_delete AFTER DELETE ON taxonomy_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_taxonomy_definitions_insert AFTER INSERT ON taxonomy_definitions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_taxonomy_definitions_update AFTER UPDATE ON taxonomy_definitions WHEN OLD."key" IS NOT NEW."key" OR OLD."label" IS NOT NEW."label" OR OLD."hierarchical" IS NOT NEW."hierarchical" OR OLD."public" IS NOT NEW."public" OR OLD."owner_kind" IS NOT NEW."owner_kind" OR OLD."owner_id" IS NOT NEW."owner_id" OR OLD."provider_status" IS NOT NEW."provider_status" OR OLD."declaration_state" IS NOT NEW."declaration_state" OR OLD."settings_json" IS NOT NEW."settings_json" OR OLD."rewrite_base" IS NOT NEW."rewrite_base" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_taxonomy_terms_delete BEFORE DELETE ON taxonomy_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_taxonomy_terms_insert AFTER INSERT ON taxonomy_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_taxonomy_terms_update AFTER UPDATE ON taxonomy_terms BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id) UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.id UNION SELECT 'term_group',json_array(OLD.kind,OLD.translation_group_id) UNION SELECT 'term' AS kind,CAST(NEW.id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.id UNION SELECT 'term_group',json_array(NEW.kind,NEW.translation_group_id)) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER taxonomy_terms_locale_guard
BEFORE UPDATE OF locale ON taxonomy_terms
WHEN OLD.locale != NEW.locale
     AND (SELECT rename_in_progress FROM site_locales_state WHERE id = 1) = 0
BEGIN
    SELECT RAISE(ABORT, 'taxonomy_term_locale_locked')
    WHERE (SELECT COUNT(*) FROM site_locales) > 1
       OR (NEW.parent_id IS NOT NULL AND EXISTS (SELECT 1 FROM taxonomy_terms p WHERE p.id = NEW.parent_id AND p.locale != NEW.locale))
       OR EXISTS (SELECT 1 FROM taxonomy_terms c WHERE c.parent_id = NEW.id AND c.locale != NEW.locale)
       OR EXISTS (SELECT 1 FROM entry_terms et JOIN content_entries e ON e.id = et.entry_id WHERE et.term_id = NEW.id AND e.locale != NEW.locale)
       OR EXISTS (SELECT 1 FROM content_entries e WHERE e.primary_category_term_id = NEW.id AND e.locale != NEW.locale);
END;
CREATE TRIGGER taxonomy_terms_parent_insert
BEFORE INSERT ON taxonomy_terms
WHEN NEW.parent_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'invalid_taxonomy_parent')
    WHERE NOT EXISTS (
        SELECT 1 FROM taxonomy_terms p JOIN taxonomy_definitions d ON d.key = NEW.kind
        WHERE p.id = NEW.parent_id AND p.kind = NEW.kind AND p.locale = NEW.locale AND d.hierarchical = 1
    );
END;
CREATE TRIGGER taxonomy_terms_parent_update
BEFORE UPDATE OF parent_id, kind, locale ON taxonomy_terms
WHEN NEW.parent_id IS NOT NULL
     AND (SELECT rename_in_progress FROM site_locales_state WHERE id = 1) = 0
BEGIN
    SELECT RAISE(ABORT, 'invalid_taxonomy_parent')
    WHERE NOT EXISTS (
        SELECT 1 FROM taxonomy_terms p JOIN taxonomy_definitions d ON d.key = NEW.kind
        WHERE p.id = NEW.parent_id AND p.kind = NEW.kind AND p.locale = NEW.locale AND d.hierarchical = 1
    );
END;
CREATE TRIGGER sitemap_term_field_media_refs_delete BEFORE DELETE ON term_field_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_term_field_media_refs_insert AFTER INSERT ON term_field_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_term_field_media_refs_update AFTER UPDATE ON term_field_media_refs BEGIN
 UPDATE sitemap_index_state SET source_revision=source_revision+1 WHERE id=1;
 INSERT INTO sitemap_source_versions(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision;
 INSERT INTO sitemap_dirty(scope_kind,scope_key,revision)
 SELECT kind,skey,(SELECT source_revision FROM sitemap_index_state WHERE id=1) FROM (SELECT NULL AS kind,NULL AS skey WHERE 0 UNION SELECT 'term' AS kind,CAST(OLD.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=OLD.term_id UNION SELECT 'term' AS kind,CAST(NEW.term_id AS TEXT) AS skey UNION SELECT 'term_group',json_array(kind,translation_group_id) FROM taxonomy_terms WHERE id=NEW.term_id) WHERE skey IS NOT NULL
 ON CONFLICT(scope_kind,scope_key) DO UPDATE SET revision=excluded.revision,expansion_cursor='null',attempts=0,next_attempt_at=0,error_code=NULL;
END;
CREATE TRIGGER sitemap_theme_active_selection_delete AFTER DELETE ON theme_active_selection BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_active_selection_insert AFTER INSERT ON theme_active_selection BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_active_selection_update AFTER UPDATE ON theme_active_selection WHEN OLD."id" IS NOT NEW."id" OR OLD."revision_id" IS NOT NEW."revision_id" OR OLD."theme_id" IS NOT NEW."theme_id" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_packages_delete AFTER DELETE ON theme_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_packages_insert AFTER INSERT ON theme_packages BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_packages_update AFTER UPDATE ON theme_packages WHEN OLD."theme_id" IS NOT NEW."theme_id" OR OLD."display_name" IS NOT NEW."display_name" OR OLD."source_format" IS NOT NEW."source_format" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_revisions_delete AFTER DELETE ON theme_revisions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_revisions_insert AFTER INSERT ON theme_revisions BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;
CREATE TRIGGER sitemap_theme_revisions_update AFTER UPDATE ON theme_revisions WHEN OLD."revision_id" IS NOT NEW."revision_id" OR OLD."theme_id" IS NOT NEW."theme_id" OR OLD."revision_digest" IS NOT NEW."revision_digest" OR OLD."source_format" IS NOT NEW."source_format" OR OLD."manifest_json" IS NOT NEW."manifest_json" OR OLD."file_digests_json" IS NOT NEW."file_digests_json" OR OLD."provenance_json" IS NOT NEW."provenance_json" BEGIN
 UPDATE sitemap_index_state SET policy_revision=policy_revision+1,source_revision=source_revision+1,phase='unbuilt' WHERE id=1;
END;

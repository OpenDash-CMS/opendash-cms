-- OpenDash Commerce Phase 2: Digital Goods, Download Grants & Order Item Snapshots (+7 sqlite_schema objects -> 454 / 1,024).

ALTER TABLE commerce_order_items
    ADD COLUMN requires_shipping_snapshot INTEGER NOT NULL DEFAULT 1 CHECK (requires_shipping_snapshot IN (0, 1));

ALTER TABLE commerce_order_items
    ADD COLUMN restocked_qty INTEGER NOT NULL DEFAULT 0 CHECK (restocked_qty >= 0);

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

CREATE INDEX idx_commerce_digital_files_entry
    ON commerce_digital_files (entry_id, position, id);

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

CREATE INDEX idx_commerce_download_grants_order
    ON commerce_download_grants (order_id, id);

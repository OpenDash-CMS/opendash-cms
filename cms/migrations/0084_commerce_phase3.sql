-- OpenDash Commerce Phase 3: Product Reviews & Ratings (+3 sqlite_schema objects -> 468 / 1,024).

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

CREATE INDEX idx_commerce_product_reviews_entry_status
    ON commerce_product_reviews (entry_id, status, created_at DESC, id DESC);

CREATE INDEX idx_commerce_product_reviews_customer
    ON commerce_product_reviews (customer_id, created_at DESC);

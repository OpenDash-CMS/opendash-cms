-- OpenDash Commerce Core relational sidecar tables (+38 sqlite_schema objects).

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

CREATE INDEX idx_commerce_product_meta_price
    ON commerce_product_meta (in_stock, price_min_minor, entry_id);

CREATE INDEX idx_commerce_product_meta_sales
    ON commerce_product_meta (sales_count DESC, entry_id DESC);

CREATE TABLE commerce_product_options (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    position INTEGER NOT NULL CHECK (position BETWEEN 0 AND 2),
    values_json TEXT NOT NULL CHECK (json_valid(values_json) AND json_type(values_json) = 'array'),
    UNIQUE (entry_id, position)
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

CREATE INDEX idx_commerce_variants_entry
    ON commerce_variants (entry_id, position, id);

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

CREATE INDEX idx_commerce_orders_created
    ON commerce_orders (created_at DESC, id DESC);

CREATE INDEX idx_commerce_orders_status
    ON commerce_orders (payment_status, fulfillment_status, id DESC);

CREATE INDEX idx_commerce_orders_phone
    ON commerce_orders (customer_phone, order_number);

CREATE INDEX idx_commerce_orders_customer
    ON commerce_orders (customer_id, id DESC);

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
);

CREATE INDEX idx_commerce_order_items_order
    ON commerce_order_items (order_id, id);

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

CREATE INDEX idx_commerce_order_events_order
    ON commerce_order_events (order_id, created_at DESC, id DESC);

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

CREATE INDEX idx_commerce_payments_order
    ON commerce_payments (order_id, id);

CREATE TABLE commerce_inventory_reservations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    checkout_token TEXT NOT NULL,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    qty INTEGER NOT NULL CHECK (qty > 0),
    expires_at INTEGER NOT NULL,
    order_id INTEGER REFERENCES commerce_orders(id) ON DELETE CASCADE
);

CREATE INDEX idx_commerce_reservations_variant_exp
    ON commerce_inventory_reservations (variant_id, expires_at);

CREATE INDEX idx_commerce_reservations_exp
    ON commerce_inventory_reservations (expires_at);

CREATE TABLE commerce_inventory_ledger (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    order_id INTEGER REFERENCES commerce_orders(id) ON DELETE SET NULL,
    delta_qty INTEGER NOT NULL,
    reason TEXT NOT NULL CHECK (reason IN ('checkout', 'cancel_restock', 'return_restock', 'admin_adjustment')),
    actor_label TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_commerce_ledger_variant
    ON commerce_inventory_ledger (variant_id, id DESC);

CREATE TABLE commerce_carts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cart_token_hash TEXT NOT NULL UNIQUE,
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    coupon_code TEXT,
    currency_code TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_commerce_carts_exp
    ON commerce_carts (expires_at);

CREATE INDEX idx_commerce_carts_customer
    ON commerce_carts (customer_id) WHERE customer_id IS NOT NULL;

CREATE TABLE commerce_cart_items (
    cart_id INTEGER NOT NULL REFERENCES commerce_carts(id) ON DELETE CASCADE,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    qty INTEGER NOT NULL CHECK (qty BETWEEN 1 AND 999),
    PRIMARY KEY (cart_id, variant_id)
) WITHOUT ROWID;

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

CREATE INDEX idx_commerce_shipping_zones_pos
    ON commerce_shipping_zones (position, id);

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

CREATE INDEX idx_commerce_shipping_rates_zone
    ON commerce_shipping_rates (zone_id, position, id);

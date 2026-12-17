-- 1. Hybrid Customer Wishlist
CREATE TABLE commerce_wishlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    customer_id INTEGER NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE UNIQUE INDEX idx_commerce_wishlists_unique
    ON commerce_wishlists (customer_id, entry_id, COALESCE(variant_id, 0));

CREATE INDEX idx_commerce_wishlists_customer_created
    ON commerce_wishlists (customer_id, created_at DESC, id DESC);

-- 2. Scheduled Flash Sale Campaigns
CREATE TABLE commerce_flash_sales (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    slug TEXT NOT NULL UNIQUE CHECK (length(slug) BETWEEN 1 AND 80),
    starts_at TEXT NOT NULL,
    ends_at TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'active', 'ended')),
    priority INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (ends_at > starts_at)
);

CREATE INDEX idx_commerce_flash_sales_window
    ON commerce_flash_sales (status, starts_at, ends_at, priority DESC);

-- 3. Flash Sale Campaign Items
CREATE TABLE commerce_flash_sale_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    flash_sale_id INTEGER NOT NULL REFERENCES commerce_flash_sales(id) ON DELETE CASCADE,
    entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
    variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
    sale_price_minor INTEGER NOT NULL CHECK (sale_price_minor > 0),
    quota_total INTEGER NOT NULL CHECK (quota_total BETWEEN 1 AND 1000000),
    quota_sold INTEGER NOT NULL DEFAULT 0 CHECK (quota_sold >= 0 AND quota_sold <= quota_total),
    per_customer_limit INTEGER CHECK (per_customer_limit IS NULL OR (per_customer_limit > 0 AND per_customer_limit <= quota_total)),
    position INTEGER NOT NULL DEFAULT 0 CHECK (position >= 0),
    UNIQUE (flash_sale_id, variant_id)
);

CREATE INDEX idx_commerce_flash_sale_items_variant
    ON commerce_flash_sale_items (variant_id, flash_sale_id);
CREATE INDEX idx_commerce_flash_sale_items_entry
    ON commerce_flash_sale_items (entry_id, flash_sale_id);

-- 4. Short-Lived Checkout Quota Reservations
CREATE TABLE commerce_flash_sale_reservations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    checkout_token TEXT NOT NULL,
    cart_token_hash TEXT NOT NULL,
    flash_sale_item_id INTEGER NOT NULL REFERENCES commerce_flash_sale_items(id) ON DELETE CASCADE,
    customer_key TEXT NOT NULL,
    qty INTEGER NOT NULL CHECK (qty > 0),
    expires_at INTEGER NOT NULL
);

CREATE INDEX idx_commerce_flash_sale_reservations_item
    ON commerce_flash_sale_reservations (flash_sale_item_id, expires_at);
CREATE INDEX idx_commerce_flash_sale_reservations_token
    ON commerce_flash_sale_reservations (checkout_token);
CREATE INDEX idx_commerce_flash_sale_reservations_cart
    ON commerce_flash_sale_reservations (cart_token_hash);

-- 5. Committed Order Allocations (decoupled from live catalog cascades via ON DELETE SET NULL)
CREATE TABLE commerce_flash_sale_allocations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES commerce_orders(id) ON DELETE CASCADE,
    order_item_id INTEGER NOT NULL REFERENCES commerce_order_items(id) ON DELETE CASCADE,
    flash_sale_id INTEGER REFERENCES commerce_flash_sales(id) ON DELETE SET NULL,
    flash_sale_item_id INTEGER REFERENCES commerce_flash_sale_items(id) ON DELETE SET NULL,
    variant_id INTEGER REFERENCES commerce_variants(id) ON DELETE SET NULL,
    customer_id INTEGER REFERENCES customers(id) ON DELETE SET NULL,
    buyer_phone_key TEXT NOT NULL DEFAULT '',
    buyer_email TEXT,
    qty INTEGER NOT NULL CHECK (qty > 0),
    released_qty INTEGER NOT NULL DEFAULT 0 CHECK (released_qty >= 0 AND released_qty <= qty),
    unit_regular_price_minor INTEGER NOT NULL CHECK (unit_regular_price_minor >= 0),
    unit_sale_price_minor INTEGER NOT NULL CHECK (unit_sale_price_minor > 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (order_item_id)
);

CREATE INDEX idx_commerce_flash_sale_allocations_order
    ON commerce_flash_sale_allocations (order_id);
CREATE INDEX idx_commerce_flash_sale_allocations_item_phone
    ON commerce_flash_sale_allocations (flash_sale_item_id, buyer_phone_key);
CREATE INDEX idx_commerce_flash_sale_allocations_item_email
    ON commerce_flash_sale_allocations (flash_sale_item_id, buyer_email)
    WHERE buyer_email IS NOT NULL;
CREATE INDEX idx_commerce_flash_sale_allocations_item_customer
    ON commerce_flash_sale_allocations (flash_sale_item_id, customer_id)
    WHERE customer_id IS NOT NULL;

-- 6. Order-Driven sales_count Tracking + One-Time Backfill
ALTER TABLE commerce_orders
    ADD COLUMN sales_counted INTEGER NOT NULL DEFAULT 0 CHECK (sales_counted IN (0, 1));

UPDATE commerce_orders
   SET sales_counted = CASE
       WHEN payment_status IN ('paid', 'partially_refunded')
        AND fulfillment_status NOT IN ('cancelled', 'returned')
       THEN 1 ELSE 0
   END;

UPDATE commerce_product_meta
   SET sales_count = COALESCE((
       SELECT SUM(MAX(0, oi.qty - oi.restocked_qty))
         FROM commerce_order_items oi
         JOIN commerce_orders o ON o.id = oi.order_id
        WHERE oi.entry_id = commerce_product_meta.entry_id
          AND o.sales_counted = 1
   ), 0);

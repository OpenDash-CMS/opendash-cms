ALTER TABLE commerce_inventory_reservations ADD COLUMN cart_token_hash TEXT;
CREATE INDEX idx_commerce_reservations_cart
    ON commerce_inventory_reservations (cart_token_hash)
    WHERE cart_token_hash IS NOT NULL;

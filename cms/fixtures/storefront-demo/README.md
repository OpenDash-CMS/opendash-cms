# Storefront Demo Fixture

Deterministic `SiteBlueprintV1` (`blueprint.json`) pairing `opendash-storefront` (`cms/examples/themes/opendash-storefront-theme/`) with OpenDash Commerce demo data.

Provisioned items:
- Active theme: `opendash-storefront` + primary & footer navigation menus + Storefront Home page (`core/product-categories`, `core/product-list` `slider` & `grid`)
- Commerce configuration: enabled in VND (`Asia/Ho_Chi_Minh`) with Vietnam flat-rate shipping zone (`VN`) and `WELCOME10` (10% off) discount code
- Taxonomy terms (`product_cat`, `product_tag`) and deterministic inline base64 `256×256` PNG media + `compare_at_minor` pricing for discount badge display
- 3 products covering all core catalog shapes:
  1. Variable product (`ao-thun-opendash` — Size `S` / `M` × Color `Black` / `White`)
  2. Simple physical product (`mu-luoi-trai-opendash`)
  3. Digital-ready product (`bo-huong-dan-opendash`, `requires_shipping: false`)

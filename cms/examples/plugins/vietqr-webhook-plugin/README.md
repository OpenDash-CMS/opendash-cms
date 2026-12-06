# VietQR Auto-Reconcile Webhook Plugin (`vietqr-webhook-plugin`)

Official OpenDash CMS `manifest_schema: 4` JavaScript example plugin demonstrating atomic payment gateway reconciliation using `od.commerce.getOrder` and `od.commerce.markOrderPaid`.

## Configuration

1. Enable Commerce (`bank_vietqr`) and install/enable `vietqr-webhook-plugin`.
2. In **Admin -> Plugins -> VietQR Auto-Reconcile Webhook -> Settings**:
   - Set **Webhook HMAC Secret** (`webhook_secret` stored encrypted in OpenDash `SecretStore`).
   - Optionally adjust **Order Number Prefix** (`order_prefix`, defaults to `OD-`).

## Signed IPN Endpoint & Provider Notes

- **Webhook URL:** `POST /api/public/p/vietqr-webhook-plugin/ipn`
- **Signature Header:** Send `X-Webhook-Signature` (`sha256=<hex>` or raw `<hex>`), `X-Signature`, or `X-Hub-Signature-256` computed as HMAC-SHA256 over the **raw JSON request body** using `webhook_secret`.
  - Note: OpenDash forwards `x-webhook-*`, `x-signature*`, and `x-hub-signature*` headers on `access: "webhook"` routes (`Authorization` and `secure-token` are stripped by the core sandbox). When connecting gateways like SePay or Casso, configure their HMAC signature header (`X-Webhook-Signature`) rather than bearer/token headers.
- **Rate Limit:** Public extension routes enforce `ExtensionRouteRateLimiter` (`30` requests / `60s` / IP by default).
- **Idempotency & Retries:** Duplicate deliveries matching an already-`paid` `transactionRef` return `{ ok: true, idempotent: true }` without duplicate order emails or hooks, while transient `error` / `amount_mismatch` / `ignored_no_order` rows are safely retried via SQLite `ON CONFLICT` UPSERT.
- **Admin View:** Open **System -> VietQR Webhook** (`iframe` backed by `GET /api/p/vietqr-webhook-plugin/reconcile-status` or action `recent_receipts`) to inspect recent reconciliation receipts.

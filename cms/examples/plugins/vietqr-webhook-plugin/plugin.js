// Official zero-build VietQR IPN auto-reconciliation plugin (manifest_schema 4).
// Type definitions: ../../../sdk/js/opendash.d.ts

function ensureSchema() {
  od.db.exec(
    "CREATE TABLE IF NOT EXISTS webhook_receipts (" +
      "transaction_ref TEXT PRIMARY KEY, " +
      "order_number TEXT, " +
      "amount_minor INTEGER NOT NULL, " +
      "status TEXT NOT NULL CHECK (status IN ('paid', 'amount_mismatch', 'error', 'ignored_no_order')), " +
      "detail TEXT, " +
      "processed_at TEXT NOT NULL" +
      ")"
  );
}

function hasReceiptsTable() {
  const row = od.db.queryOne(
    "SELECT 1 AS ok FROM sqlite_master WHERE type = 'table' AND name = 'webhook_receipts' LIMIT 1",
    []
  );
  return Boolean(row && row.ok);
}

function upsertReceipt(txRef, orderNumber, amountMinor, status, detail) {
  od.db.exec(
    "INSERT INTO webhook_receipts (transaction_ref, order_number, amount_minor, status, detail, processed_at) " +
      "VALUES (?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) " +
      "ON CONFLICT(transaction_ref) DO UPDATE SET " +
      "order_number = excluded.order_number, " +
      "amount_minor = excluded.amount_minor, " +
      "status = excluded.status, " +
      "detail = excluded.detail, " +
      "processed_at = excluded.processed_at",
    [txRef, orderNumber, amountMinor, status, detail || null]
  );
}

function readSignatureHeader(sigHeaders) {
  if (!sigHeaders || typeof sigHeaders !== "object") return "";
  const wanted = ["x-webhook-signature", "x-signature", "x-hub-signature-256"];
  const keys = Object.keys(sigHeaders);
  for (let i = 0; i < wanted.length; i++) {
    for (let j = 0; j < keys.length; j++) {
      if (keys[j].toLowerCase() === wanted[i]) {
        const raw = String(sigHeaders[keys[j]] || "").trim();
        if (raw) {
          return raw.toLowerCase().startsWith("sha256=") ? raw.slice(7).trim() : raw;
        }
      }
    }
  }
  return "";
}

function extractOrderNumber(contentText, orderPrefix) {
  const cleanPrefix = (orderPrefix && orderPrefix.trim()) ? orderPrefix.trim() : "OD-";
  const escaped = cleanPrefix.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const re = new RegExp("(?:^|[^A-Z0-9])(" + escaped + "\\d{4,8}-[A-Z0-9]{4,12})(?![A-Z0-9])", "i");
  const m = re.exec(String(contentText || ""));
  return m ? m[1].toUpperCase() : null;
}

function jsonResp(status, data) {
  return { status, content_type: "application/json", json: data };
}

od.addRoute("ipn", (env) => {
  const sec = od.secret.get("webhook_secret");
  const secret = sec && typeof sec.value === "string" ? sec.value.trim() : "";
  if (!secret) {
    return jsonResp(503, { ok: false, error: "webhook_secret_unconfigured" });
  }

  const payload = (env && env.payload) || {};
  const rawBody = typeof payload.raw_body === "string" ? payload.raw_body : "";
  if (!rawBody) {
    return jsonResp(400, { ok: false, error: "missing_raw_body" });
  }

  const providedSig = readSignatureHeader(payload.signature_headers);
  const expectedSig = od.crypto.hmacSha256(secret, rawBody, "hex");
  if (!providedSig || !od.crypto.timingSafeEqual(providedSig.toLowerCase(), expectedSig.toLowerCase())) {
    return jsonResp(401, { ok: false, error: "invalid_signature" });
  }

  let body = payload.body;
  if (!body || typeof body !== "object") {
    try {
      body = JSON.parse(rawBody);
    } catch (_) {
      return jsonResp(400, { ok: false, error: "invalid_json" });
    }
  }

  const transactionRef = String(body.transactionRef ?? body.referenceCode ?? body.tx_id ?? "").trim();
  if (!transactionRef || transactionRef.length > 120) {
    return jsonResp(400, { ok: false, error: "invalid_transaction_ref" });
  }
  const rawAmount = body.amount !== undefined ? body.amount : body.amount_minor;
  const amount = Number(rawAmount);
  if (!Number.isSafeInteger(amount) || amount <= 0) {
    return jsonResp(400, { ok: false, error: "invalid_amount" });
  }

  const sResp = od.settings.get() || {};
  const orderPrefix = (sResp.settings && typeof sResp.settings.order_prefix === "string")
    ? sResp.settings.order_prefix
    : "OD-";
  const contentText = body.content ?? body.transfer_content ?? body.description ?? body.order_number ?? "";
  const orderNumber = extractOrderNumber(contentText, orderPrefix);

  ensureSchema();
  const existing = od.db.queryOne(
    "SELECT transaction_ref, order_number, amount_minor, status FROM webhook_receipts WHERE transaction_ref = ?",
    [transactionRef]
  );
  if (existing && existing.status === "paid") {
    if (Number(existing.amount_minor) !== amount) {
      return jsonResp(409, { ok: false, error: "gateway_conflict", message: "Amount mismatch on paid receipt." });
    }
    if (orderNumber && existing.order_number && orderNumber.toUpperCase() !== String(existing.order_number).toUpperCase()) {
      return jsonResp(409, { ok: false, error: "gateway_conflict", message: "Transaction already bound to another order." });
    }
    return jsonResp(200, {
      ok: true,
      idempotent: true,
      transaction_ref: transactionRef,
      order_number: existing.order_number,
    });
  }

  if (!orderNumber) {
    upsertReceipt(transactionRef, null, amount, "ignored_no_order", "No order number matched transfer content");
    return jsonResp(200, { ok: true, ignored: true, reason: "ignored_no_order" });
  }

  try {
    od.commerce.getOrder({ orderNumber });
  } catch (err) {
    const msg = String((err && err.message) || err);
    upsertReceipt(transactionRef, orderNumber, amount, "error", msg);
    return jsonResp(msg.includes("not_found:") ? 404 : 400, { ok: false, error: msg });
  }

  try {
    const res = od.commerce.markOrderPaid({
      orderNumber,
      expectedAmountMinor: amount,
      currencyCode: body.currencyCode || body.currency_code || undefined,
      gatewayId: "vietqr-webhook-plugin",
      transactionRef,
      note: "Auto-reconciled via VietQR IPN",
    });
    upsertReceipt(transactionRef, res.order.order_number, amount, "paid", res.idempotent ? "idempotent" : "paid");
    od.log.info("VietQR IPN confirmed order " + res.order.order_number + " (" + transactionRef + ")");
    return jsonResp(200, {
      ok: true,
      idempotent: Boolean(res.idempotent),
      order_number: res.order.order_number,
      payment_status: res.order.payment_status,
    });
  } catch (err) {
    const msg = String((err && err.message) || err);
    const receiptStatus = msg.includes("amount_mismatch:") ? "amount_mismatch" : "error";
    upsertReceipt(transactionRef, orderNumber, amount, receiptStatus, msg);
    const httpStatus = msg.includes("gateway_conflict:") || msg.includes("order_cancelled:")
      ? 409
      : (msg.includes("amount_mismatch:") || msg.includes("currency_mismatch:") || msg.includes("invalid_")
          ? 422
          : (msg.includes("service_unavailable:") ? 503 : 400));
    return jsonResp(httpStatus, { ok: false, error: msg });
  }
});

od.addRoute("reconcile-status-page", () => {
  const q = hasReceiptsTable()
    ? od.db.query(
        "SELECT transaction_ref, order_number, amount_minor, status, detail, processed_at " +
          "FROM webhook_receipts ORDER BY processed_at DESC LIMIT 50",
        []
      )
    : { rows: [] };
  const rows = (q && Array.isArray(q.rows)) ? q.rows : [];
  let tableBody = "";
  if (rows.length === 0) {
    tableBody = '<tr><td colspan="6">' + od.escapeHtml(od.i18n.__("No webhook receipts recorded yet.")) + "</td></tr>";
  } else {
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      tableBody += "<tr>" +
        "<td><code>" + od.escapeHtml(r.transaction_ref) + "</code></td>" +
        "<td>" + od.escapeHtml(r.order_number || "-") + "</td>" +
        "<td>" + od.escapeHtml(String(r.amount_minor)) + "</td>" +
        "<td>" + od.escapeHtml(r.status) + "</td>" +
        "<td>" + od.escapeHtml(r.detail || "") + "</td>" +
        "<td>" + od.escapeHtml(r.processed_at) + "</td>" +
        "</tr>";
    }
  }
  const html = "<section>" +
    "<h1>" + od.escapeHtml(od.i18n.__("VietQR Auto-Reconciliation Receipts")) + "</h1>" +
    "<p>" + od.escapeHtml(od.i18n.__("Latest signed IPN deliveries stored in this plugin's isolated SQLite database.")) + "</p>" +
    "<table><thead><tr>" +
    "<th>" + od.escapeHtml(od.i18n.__("Transaction Ref")) + "</th>" +
    "<th>" + od.escapeHtml(od.i18n.__("Order Number")) + "</th>" +
    "<th>" + od.escapeHtml(od.i18n.__("Amount (minor)")) + "</th>" +
    "<th>" + od.escapeHtml(od.i18n.__("Status")) + "</th>" +
    "<th>" + od.escapeHtml(od.i18n.__("Detail")) + "</th>" +
    "<th>" + od.escapeHtml(od.i18n.__("Processed At")) + "</th>" +
    "</tr></thead><tbody>" + tableBody + "</tbody></table>" +
    "</section>";
  return { status: 200, layout: "standalone", content_type: "text/html", body: html };
});

od.addAction("recent_receipts", () => {
  if (!hasReceiptsTable()) {
    return { items: [] };
  }
  const q = od.db.query(
    "SELECT transaction_ref, order_number, amount_minor, status, detail, processed_at " +
      "FROM webhook_receipts ORDER BY processed_at DESC LIMIT 50",
    []
  );
  return { items: (q && Array.isArray(q.rows)) ? q.rows : [] };
});

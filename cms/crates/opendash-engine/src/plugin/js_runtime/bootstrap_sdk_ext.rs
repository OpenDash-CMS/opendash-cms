pub(super) const OD_BOOTSTRAP_SDK_EXT_JS: &str = r#"
(function() {
  globalThis.__od_build_sdk_ext = function(_invoke) {
    return {
      db: (() => {
        const queryFn = (sql, params) => {
          const req = {
            op: "db_query",
            sql: String(sql == null ? "" : sql),
            params: Array.isArray(params) ? params : [],
          };
          return _invoke(req).data;
        };
        return Object.freeze({
          query: queryFn,
          queryOne(sql, params) {
            const res = queryFn(sql, params);
            return res && Array.isArray(res.rows) && res.rows.length > 0 ? res.rows[0] : null;
          },
          exec(sql, params) {
            const req = {
              op: "db_exec",
              sql: String(sql == null ? "" : sql),
              params: Array.isArray(params) ? params : [],
            };
            return _invoke(req).data;
          },
          batch(statements) {
            const list = Array.isArray(statements)
              ? statements.map((item) => {
                  if (typeof item === "string") {
                    return { sql: item, params: [] };
                  }
                  const obj = item && typeof item === "object" ? item : {};
                  return {
                    sql: String(obj.sql == null ? "" : obj.sql),
                    params: Array.isArray(obj.params) ? obj.params : [],
                  };
                })
              : [];
            const resp = _invoke({ op: "db_batch", statements: list });
            return resp && resp.data && Array.isArray(resp.data.results)
              ? resp.data.results
              : [];
          },
        });
      })(),
      crypto: Object.freeze({
        sha256(data, encoding) {
          const req = { op: "crypto_sha256", data: String(data == null ? "" : data) };
          if (encoding !== undefined && encoding !== null) req.encoding = String(encoding);
          return _invoke(req).data.digest;
        },
        hmacSha256(key, data, encoding) {
          const req = {
            op: "crypto_hmac_sha256",
            key: String(key == null ? "" : key),
            data: String(data == null ? "" : data),
          };
          if (encoding !== undefined && encoding !== null) req.encoding = String(encoding);
          return _invoke(req).data.digest;
        },
        randomBytes(length, encoding) {
          const req = { op: "crypto_random_bytes", length: Number(length || 32) };
          if (encoding !== undefined && encoding !== null) req.encoding = String(encoding);
          return _invoke(req).data.bytes;
        },
        timingSafeEqual(a, b) {
          const req = {
            op: "crypto_timing_safe_equal",
            a: String(a == null ? "" : a),
            b: String(b == null ? "" : b),
          };
          return Boolean(_invoke(req).data.equal);
        },
        hashPassword(password) {
          return _invoke({
            op: "crypto_hash_password",
            password: String(password == null ? "" : password),
          }).data.hash;
        },
        verifyPassword(password, hash) {
          return Boolean(_invoke({
            op: "crypto_verify_password",
            password: String(password == null ? "" : password),
            hash: String(hash == null ? "" : hash),
          }).data.valid);
        },
      }),
      mail: Object.freeze({
        send(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const req = {
            op: "mail_send",
            to: String(o.to == null ? "" : o.to),
            subject: String(o.subject == null ? "" : o.subject),
            text: String(o.text == null ? "" : o.text),
          };
          if (o.html !== undefined && o.html !== null) req.html = String(o.html);
          const rt = o.reply_to !== undefined && o.reply_to !== null ? o.reply_to : o.replyTo;
          if (rt !== undefined && rt !== null) req.reply_to = String(rt);
          return _invoke(req).data;
        },
      }),
      customer: Object.freeze({
        get(idOrOpts) {
          const req = (idOrOpts && typeof idOrOpts === "object")
            ? {
                op: "customer_get",
                id: idOrOpts.id != null ? Number(idOrOpts.id) : undefined,
                email: idOrOpts.email != null ? String(idOrOpts.email) : undefined,
              }
            : { op: "customer_get", id: Number(idOrOpts) };
          const d = _invoke(req).data;
          return d ? d.customer : null;
        },
        getByEmail(email) {
          const d = _invoke({ op: "customer_get", email: String(email == null ? "" : email) }).data;
          return d ? d.customer : null;
        },
        list(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          return _invoke({
            op: "customer_list",
            search: o.search != null ? String(o.search) : undefined,
            status: o.status != null ? String(o.status) : undefined,
            limit: o.limit != null ? Number(o.limit) : undefined,
            offset: o.offset != null ? Number(o.offset) : undefined,
          }).data;
        },
        create(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const req = {
            op: "customer_create",
            email: String(o.email == null ? "" : o.email),
            password: String(o.password == null ? "" : o.password),
          };
          const dn = o.display_name !== undefined ? o.display_name : o.displayName;
          if (dn !== undefined && dn !== null) req.display_name = String(dn);
          if (o.meta && typeof o.meta === "object") req.meta = o.meta;
          return _invoke(req).data.customer;
        },
        update(id, patch) {
          const p = patch && typeof patch === "object" ? patch : {};
          const req = { op: "customer_update", id: Number(id) };
          const dn = p.display_name !== undefined ? p.display_name : p.displayName;
          if (dn !== undefined && dn !== null) req.display_name = String(dn);
          if (p.status !== undefined && p.status !== null) req.status = String(p.status);
          const ev = p.email_verified !== undefined ? p.email_verified : p.emailVerified;
          if (typeof ev === "boolean") req.email_verified = ev;
          if (p.meta && typeof p.meta === "object") req.meta = p.meta;
          if (typeof (p.merge_meta !== undefined ? p.merge_meta : p.mergeMeta) === "boolean") {
            req.merge_meta = Boolean(p.merge_meta !== undefined ? p.merge_meta : p.mergeMeta);
          }
          return _invoke(req).data.customer;
        },
        updateMeta(id, metaPatch, merge) {
          return _invoke({
            op: "customer_update",
            id: Number(id),
            meta: metaPatch && typeof metaPatch === "object" ? metaPatch : {},
            merge_meta: merge === undefined ? true : Boolean(merge),
          }).data.customer;
        },
        verifyPassword(email, password) {
          return _invoke({
            op: "customer_verify_password",
            email: String(email == null ? "" : email),
            password: String(password == null ? "" : password),
          }).data;
        },
      }),
      renderTemplate(name, data) {
        return _invoke({
          op: "template_render",
          template: String(name == null ? "" : name),
          data: data !== undefined && data !== null ? data : {},
        }).data;
      },
      emit(event, payload) {
        return _invoke({
          op: "custom_hook_emit",
          event: String(event == null ? "" : event),
          payload: payload === undefined ? {} : payload,
        }).data;
      },
      applyFilters(filterName, value, context) {
        const req = {
          op: "custom_filter_apply",
          filter_name: String(filterName == null ? "" : filterName),
          value: value === undefined ? null : value,
        };
        if (context !== undefined) req.context = context;
        return _invoke(req).data.value;
      },
      media: Object.freeze({
        upload(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const req = { op: "media_upload" };
          if (o.upload_token != null) req.upload_token = String(o.upload_token);
          if (o.uploadToken != null && !req.upload_token) req.upload_token = String(o.uploadToken);
          if (o.data_base64 != null) req.data_base64 = String(o.data_base64);
          if (o.dataBase64 != null && !req.data_base64) req.data_base64 = String(o.dataBase64);
          if (o.filename != null) req.filename = String(o.filename);
          if (o.content_type != null) req.content_type = String(o.content_type);
          if (o.contentType != null && !req.content_type) req.content_type = String(o.contentType);
          if (o.title != null) req.title = String(o.title);
          const alt = o.alt_text !== undefined ? o.alt_text : o.alt;
          if (alt != null) req.alt_text = String(alt);
          return _invoke(req).data.media;
        },
        delete(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          return _invoke({
            op: "media_delete",
            media_id: String(o.media_id != null ? o.media_id : (o.id != null ? o.id : "")),
            expected_generation: Number(o.expected_generation),
            expected_version: Number(o.expected_version),
          }).data;
        },
      }),
      taxonomy: Object.freeze({
        create(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const req = {
            op: "taxonomy_create",
            kind: String(o.kind == null ? "" : o.kind),
            name: String(o.name == null ? "" : o.name),
          };
          if (o.slug != null) req.slug = String(o.slug);
          const pid = o.parent_id !== undefined ? o.parent_id : o.parentId;
          if (pid != null) req.parent_id = Number(pid);
          if (o.locale != null) req.locale = String(o.locale);
          if (o.description != null) req.description = String(o.description);
          const so = o.sort_order !== undefined ? o.sort_order : o.sortOrder;
          if (so != null) req.sort_order = Number(so);
          const img = o.featured_image_media_id !== undefined ? o.featured_image_media_id : o.featuredImageMediaId;
          if (img != null) req.featured_image_media_id = String(img);
          if (o.values && typeof o.values === "object") req.values = o.values;
          return _invoke(req).data.term;
        },
        update(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const ev = o.expected_version !== undefined ? o.expected_version : o.expectedVersion;
          const req = {
            op: "taxonomy_update",
            id: Number(o.id),
            expected_version: Number(ev),
          };
          if (o.name != null) req.name = String(o.name);
          if (o.slug != null) req.slug = String(o.slug);
          const pid = o.parent_id !== undefined ? o.parent_id : o.parentId;
          if (pid !== undefined) req.parent_id = pid === null ? null : Number(pid);
          if (o.description != null) req.description = String(o.description);
          const so = o.sort_order !== undefined ? o.sort_order : o.sortOrder;
          if (so != null) req.sort_order = Number(so);
          const img = o.featured_image_media_id !== undefined ? o.featured_image_media_id : o.featuredImageMediaId;
          if (img !== undefined) req.featured_image_media_id = img === null ? null : String(img);
          if (o.values && typeof o.values === "object") req.values = o.values;
          return _invoke(req).data.term;
        },
        delete(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const ev = o.expected_version !== undefined ? o.expected_version : o.expectedVersion;
          return _invoke({
            op: "taxonomy_delete",
            id: Number(o.id),
            expected_version: Number(ev),
          }).data;
        },
      }),
      jobs: Object.freeze({
        enqueue(jobName, payload, opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const req = {
            op: "job_enqueue",
            job_name: String(jobName == null ? "" : jobName),
            payload: payload === undefined ? {} : payload,
          };
          const idem = o.idempotency_key !== undefined ? o.idempotency_key : o.idempotencyKey;
          if (idem != null) req.idempotency_key = String(idem);
          const delay = o.delay_secs !== undefined ? o.delay_secs : o.delaySecs;
          if (delay != null) req.delay_secs = Number(delay);
          const ma = o.max_attempts !== undefined ? o.max_attempts : o.maxAttempts;
          if (ma != null) req.max_attempts = Number(ma);
          return _invoke(req).data;
        },
        status(jobId) {
          return _invoke({
            op: "job_status",
            job_id: String(jobId == null ? "" : jobId),
          }).data.job;
        },
      }),
      commerce: Object.freeze({
        getOrder(optsOrId) {
          const req = (optsOrId && typeof optsOrId === "object")
            ? {
                op: "commerce_get_order",
                id: optsOrId.id != null ? Number(optsOrId.id) : undefined,
                order_number: (optsOrId.orderNumber !== undefined ? optsOrId.orderNumber : optsOrId.order_number) != null
                  ? String(optsOrId.orderNumber !== undefined ? optsOrId.orderNumber : optsOrId.order_number)
                  : undefined,
              }
            : (typeof optsOrId === "number"
                ? { op: "commerce_get_order", id: Number(optsOrId) }
                : { op: "commerce_get_order", order_number: String(optsOrId == null ? "" : optsOrId) });
          return _invoke(req).data;
        },
        markOrderPaid(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const onum = o.orderNumber !== undefined ? o.orderNumber : o.order_number;
          const amt = o.expectedAmountMinor !== undefined ? o.expectedAmountMinor : o.expected_amount_minor;
          const cur = o.currencyCode !== undefined ? o.currencyCode : o.currency_code;
          const gw = o.gatewayId !== undefined ? o.gatewayId : o.gateway_id;
          const tx = o.transactionRef !== undefined ? o.transactionRef : o.transaction_ref;
          const req = {
            op: "commerce_mark_order_paid",
            expected_amount_minor: Number(amt),
            gateway_id: String(gw == null ? "" : gw),
            transaction_ref: String(tx == null ? "" : tx),
          };
          if (o.id != null) req.id = Number(o.id);
          if (onum != null) req.order_number = String(onum);
          if (cur != null) req.currency_code = String(cur);
          if (o.note != null) req.note = String(o.note);
          return _invoke(req).data;
        },
        updateFulfillment(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const onum = o.orderNumber !== undefined ? o.orderNumber : o.order_number;
          const tn = o.trackingNumber !== undefined ? o.trackingNumber : o.tracking_number;
          const tu = o.trackingUrl !== undefined ? o.trackingUrl : o.tracking_url;
          const req = {
            op: "commerce_update_fulfillment",
            status: String(o.status == null ? "" : o.status),
          };
          if (o.id != null) req.id = Number(o.id);
          if (onum != null) req.order_number = String(onum);
          if (tn !== undefined) req.tracking_number = tn === null ? "" : String(tn);
          if (tu !== undefined) req.tracking_url = tu === null ? "" : String(tu);
          if (typeof o.restock === "boolean") req.restock = o.restock;
          if (o.note != null) req.note = String(o.note);
          return _invoke(req).data;
        },
        addOrderNote(opts) {
          const o = opts && typeof opts === "object" ? opts : {};
          const onum = o.orderNumber !== undefined ? o.orderNumber : o.order_number;
          const req = {
            op: "commerce_add_order_note",
            message: String(o.message == null ? "" : o.message),
          };
          if (o.id != null) req.id = Number(o.id);
          if (onum != null) req.order_number = String(onum);
          return _invoke(req).data;
        },
      }),
    };
  };
})();
"#;

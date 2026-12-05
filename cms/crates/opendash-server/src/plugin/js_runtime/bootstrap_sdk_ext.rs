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
    };
  };
})();
"#;

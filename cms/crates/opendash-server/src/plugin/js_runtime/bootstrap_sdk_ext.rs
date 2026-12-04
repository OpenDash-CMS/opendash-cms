pub(super) const OD_BOOTSTRAP_SDK_EXT_JS: &str = r#"
(function() {
  globalThis.__od_build_sdk_ext = function(_invoke) {
    return {
      db: Object.freeze({
        query(sql, params) {
          const req = {
            op: "db_query",
            sql: String(sql == null ? "" : sql),
            params: Array.isArray(params) ? params : [],
          };
          return _invoke(req).data;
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
      }),
    };
  };
})();
"#;

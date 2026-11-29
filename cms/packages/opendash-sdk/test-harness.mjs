export function createTestHost(options = {}) {
  const kvStore = new Map(Object.entries(options.kv || {}));
  const contentEntries = Array.isArray(options.content) ? [...options.content] : [];
  const taxonomyMap = options.taxonomy || {};
  const mediaMap = options.media || {};
  const siteOptions = options.siteOptions || {};
  const settings = options.settings || {};
  const secrets = options.secrets || {};
  const logs = [];
  const savedContent = [];
  const deletedContent = [];
  const httpRequests = [];

  const hooks = Object.create(null);
  const filters = Object.create(null);
  const actions = Object.create(null);
  const routes = Object.create(null);
  const crons = Object.create(null);

  let inRegistration = false;

  function assertHostCallAllowed() {
    if (inRegistration) {
      throw new Error(
        "top_level_host_call_forbidden: Cannot invoke Host Op at top-level; call inside od.on/addFilter/addAction/addRoute/onCron."
      );
    }
  }

  function ensureReg(kind, name, fn) {
    if (typeof name !== "string" || name.length === 0) {
      throw new TypeError(`od.${kind} requires a non-empty string name.`);
    }
    if (typeof fn !== "function") {
      throw new TypeError(`od.${kind} requires a handler function.`);
    }
  }

  function escapeHtml(input) {
    return String(input == null ? "" : input)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function escapeAttr(input) {
    return escapeHtml(input).replace(/`/g, "&#96;");
  }

  const od = Object.freeze({
    on(event, handler) {
      ensureReg("on", event, handler);
      if (!hooks[event]) hooks[event] = [];
      hooks[event].push(handler);
    },
    addFilter(filterName, handler) {
      ensureReg("addFilter", filterName, handler);
      if (!filters[filterName]) filters[filterName] = [];
      filters[filterName].push(handler);
    },
    addAction(actionId, handler) {
      ensureReg("addAction", actionId, handler);
      actions[actionId] = handler;
    },
    addRoute(routeId, handler) {
      ensureReg("addRoute", routeId, handler);
      routes[routeId] = handler;
    },
    onCron(jobId, handler) {
      ensureReg("onCron", jobId, handler);
      crons[jobId] = handler;
    },
    kv: Object.freeze({
      get(key) {
        assertHostCallAllowed();
        const k = String(key);
        return kvStore.has(k) ? kvStore.get(k) : null;
      },
      set(key, value) {
        assertHostCallAllowed();
        kvStore.set(String(key), value === undefined ? null : value);
      },
      delete(key) {
        assertHostCallAllowed();
        return { deleted: kvStore.delete(String(key)) };
      },
      list(prefix, limit = 50) {
        assertHostCallAllowed();
        const items = [];
        for (const [k, v] of kvStore.entries()) {
          if (prefix == null || k.startsWith(String(prefix))) {
            items.push({ key: k, value: v });
            if (items.length >= Number(limit)) break;
          }
        }
        return { items };
      },
    }),
    i18n: Object.freeze({
      __(msgid) {
        assertHostCallAllowed();
        return String(msgid);
      },
      _x(msgid) {
        assertHostCallAllowed();
        return String(msgid);
      },
      _n(singular, plural, count) {
        assertHostCallAllowed();
        return Number(count) === 1 ? String(singular) : String(plural);
      },
      _nx(singular, plural, count) {
        assertHostCallAllowed();
        return Number(count) === 1 ? String(singular) : String(plural);
      },
      batch(items) {
        assertHostCallAllowed();
        return Array.isArray(items) ? items.map((it) => String(it?.msgid ?? "")) : [];
      },
    }),
    content: Object.freeze({
      get(typeKey, entryId, locale) {
        assertHostCallAllowed();
        const found = contentEntries.find(
          (e) =>
            e.type_key === String(typeKey) &&
            Number(e.id) === Number(entryId) &&
            (locale == null || e.locale === String(locale))
        );
        return { entry: found || null };
      },
      list(params, maybeOpts) {
        assertHostCallAllowed();
        const opts = typeof params === "string" ? { ...(maybeOpts || {}), type_key: params } : params || {};
        const filtered = contentEntries.filter(
          (e) =>
            e.type_key === String(opts.type_key || "") &&
            (opts.locale == null || e.locale === String(opts.locale)) &&
            (!opts.published_only || e.status === "published")
        );
        const offset = Number(opts.offset || 0);
        const limit = Number(opts.limit || 20);
        return { items: filtered.slice(offset, offset + limit), total: filtered.length };
      },
      save(params) {
        assertHostCallAllowed();
        savedContent.push({ ...(params || {}) });
      },
      delete(params) {
        assertHostCallAllowed();
        const p = params || {};
        deletedContent.push({ ...p });
        return { staged: true, operation: "trash", entry_id: Number(p.entry_id) };
      },
      trashGet() {
        assertHostCallAllowed();
        return { entry: null };
      },
      trashList() {
        assertHostCallAllowed();
        return { items: [], total: 0, limit: 20, offset: 0 };
      },
      restore(params) {
        assertHostCallAllowed();
        return { staged: true, operation: "restore", entry_id: Number(params?.entry_id) };
      },
      purge(params) {
        assertHostCallAllowed();
        return { staged: true, operation: "purge", entry_id: Number(params?.entry_id) };
      },
    }),
    taxonomy: Object.freeze({
      list(kind, _locale, limit = 50) {
        assertHostCallAllowed();
        const items = taxonomyMap[String(kind)] || [];
        return { items: items.slice(0, Number(limit)) };
      },
    }),
    media: Object.freeze({
      get(mediaId) {
        assertHostCallAllowed();
        return { media: mediaMap[String(mediaId)] || null };
      },
    }),
    site: Object.freeze({
      options() {
        assertHostCallAllowed();
        return { options: { ...siteOptions } };
      },
    }),
    settings: Object.freeze({
      get() {
        assertHostCallAllowed();
        return { settings: { ...settings } };
      },
    }),
    secret: Object.freeze({
      get(key) {
        assertHostCallAllowed();
        const k = String(key);
        return { value: Object.prototype.hasOwnProperty.call(secrets, k) ? secrets[k] : null };
      },
    }),
    http: Object.freeze({
      request(params) {
        assertHostCallAllowed();
        const req = {
          method: String(params?.method || "GET"),
          url: String(params?.url || ""),
          headers: params?.headers || {},
          body: params?.body != null ? String(params.body) : undefined,
          timeout_ms: params?.timeout_ms != null ? Number(params.timeout_ms) : undefined,
        };
        httpRequests.push(req);
        if (typeof options.httpHandler === "function") {
          const r = options.httpHandler(req);
          return { status: r.status, headers: r.headers || {}, body: r.body || "" };
        }
        return { status: 200, headers: {}, body: "" };
      },
    }),
    log: Object.freeze({
      info(message) {
        assertHostCallAllowed();
        logs.push({ level: "info", message: String(message ?? "") });
      },
      warn(message) {
        assertHostCallAllowed();
        logs.push({ level: "warn", message: String(message ?? "") });
      },
      error(message) {
        assertHostCallAllowed();
        logs.push({ level: "error", message: String(message ?? "") });
      },
    }),
    escapeHtml,
    escapeAttr,
  });

  function loadModule(registerFn) {
    if (typeof registerFn !== "function") {
      throw new TypeError("loadModule requires a function receiving (od).");
    }
    inRegistration = true;
    try {
      registerFn(od);
    } finally {
      inRegistration = false;
    }
  }

  async function dispatch(rawEnv) {
    const env = {
      envelope_version: 2,
      kind: "hook",
      occurred_at_ms: Date.now(),
      correlation_id: "test-corr",
      principal: "system",
      dispatch_depth: 0,
      payload: {},
      ...(rawEnv || {}),
    };
    const { kind, event } = env;

    if (kind === "cron") {
      const jobId = typeof event === "string" && event.startsWith("cron:") ? event.slice(5) : String(event || "");
      const fn = crons[jobId] || (hooks[`cron:${jobId}`] && hooks[`cron:${jobId}`][0]);
      if (!fn) return { ok: false, error_type: "invalid_output", error: `Missing JS cron handler '${jobId}'.` };
      const res = await fn(env);
      return { ok: true, value: res === undefined ? { ok: true } : res };
    }

    if (kind === "action") {
      const actionId =
        typeof event === "string" && event.startsWith("action:") ? event.slice(7) : String(event || "");
      const fn = actions[actionId] || (hooks[event] && hooks[event][0]);
      if (!fn) return { ok: false, error_type: "invalid_output", error: `Missing JS action handler '${actionId}'.` };
      const res = await fn(env);
      return { ok: true, value: res === undefined ? {} : res };
    }

    if (kind === "route") {
      const routeId =
        env.payload && typeof env.payload.route_id === "string"
          ? env.payload.route_id
          : typeof event === "string" && event.startsWith("route:")
            ? event.slice(6)
            : String(event || "");
      const fn = routes[routeId];
      if (!fn) return { ok: false, error_type: "invalid_output", error: `Missing JS route handler '${routeId}'.` };
      const res = await fn(env);
      return { ok: true, value: res === undefined ? null : res };
    }

    if (kind === "filter") {
      const list = filters[event];
      if (!list || list.length === 0) return { ok: true, value: null };
      let out = null;
      for (const fn of list) {
        const res = await fn(env);
        if (res !== undefined) out = res;
      }
      return { ok: true, value: out };
    }

    const hookList = hooks[event];
    if (!hookList || hookList.length === 0) {
      return { ok: true, value: event === "content/before_save" ? { decision: "allow" } : { ok: true } };
    }
    let out = event === "content/before_save" ? { decision: "allow" } : { ok: true };
    for (const fn of hookList) {
      const res = await fn(env);
      if (res !== undefined) {
        out = res;
        if (event === "content/before_save" && res && typeof res === "object" && res.decision === "veto") {
          return { ok: true, value: res };
        }
      }
    }
    return { ok: true, value: out };
  }

  return {
    od,
    state: { kv: kvStore, logs, savedContent, deletedContent, httpRequests },
    loadModule,
    dispatch,
    runAction(actionId, payload = {}, principal = "admin") {
      return dispatch({ kind: "action", event: `action:${actionId}`, payload, principal });
    },
    runRoute(routeId, payload = {}, principal = "public") {
      return dispatch({ kind: "route", event: `route:${routeId}`, payload: { route_id: routeId, ...payload }, principal });
    },
    runCron(jobId, payload = {}) {
      return dispatch({ kind: "cron", event: `cron:${jobId}`, payload, principal: "system" });
    },
  };
}

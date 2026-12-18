(function () {
  if (typeof window === "undefined" || window.__odCommerceBooted) return;
  window.__odCommerceBooted = true;

  var CART_HINT_KEY = "od_cart_active";
  var WISHLIST_STORAGE_KEY = "od_wishlist_v1";
  var COMPARE_STORAGE_KEY = "od_compare_v1";
  var RECENTLY_VIEWED_KEY = "od_recently_viewed_v1";
  var CUSTOMER_HINT_COOKIE = "od_customer_logged_in";
  var MAX_WISHLIST_ITEMS = 100;
  var MAX_COMPARE_ITEMS = 4;
  var MAX_RECENTLY_VIEWED = 16;
  var lastCart = null;
  var cachedCustomerCsrf = null;
  var wishlistCtrl = null;
  var compareCtrl = null;
  var countdownTimer = null;
  var countdownTickFn = function () {};

  function genUuid() {
    if (window.crypto && typeof window.crypto.randomUUID === "function") {
      return window.crypto.randomUUID();
    }
    return "od-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 12);
  }

  function isSafeUrl(u) {
    return typeof u === "string"
      && !/[\u0000-\u001f\u007f\\]/.test(u)
      && (/^\/(?![/\\])/.test(u) || /^https?:\/\//i.test(u));
  }

  function safeUrlOr(u, fallback) {
    return isSafeUrl(u) ? u : fallback;
  }

  function readShellConfig() {
    var el = document.getElementById("od-commerce-config");
    var base = {
      locale: "vi",
      prefix: "",
      shop_url: "/shop",
      cart_url: "/cart",
      checkout_url: "/checkout",
      order_received_url: "/order-received",
      orders_lookup_url: "/orders/lookup",
      account_url: "/account",
      account_orders_url: "/account/orders",
      labels: {}
    };
    if (!el) return base;
    try {
      var parsed = JSON.parse(el.textContent || "{}");
      return Object.assign(base, parsed || {}, { labels: Object.assign({}, base.labels, (parsed && parsed.labels) || {}) });
    } catch (_) {
      return base;
    }
  }

  var shellCfg = readShellConfig();

  function lbl(key, fallback) {
    return (shellCfg.labels && shellCfg.labels[key]) || fallback;
  }

  function readHint() {
    try { return window.localStorage.getItem(CART_HINT_KEY); } catch (_) { return null; }
  }

  function setCartActiveHint(count) {
    try {
      if (Number(count || 0) > 0) window.localStorage.setItem(CART_HINT_KEY, "1");
      else window.localStorage.removeItem(CART_HINT_KEY);
    } catch (_) {}
  }

  function parsePositiveInt(raw) {
    var n = parseInt(String(raw || "0"), 10);
    return Number.isFinite(n) && n > 0 ? n : null;
  }

  function currentLocale() {
    return (typeof shellCfg.locale === "string" && shellCfg.locale.trim()) ? shellCfg.locale.trim() : "vi";
  }

  function readStorageJson(key, fallback) {
    try {
      var raw = window.localStorage.getItem(key);
      if (!raw) return fallback;
      var parsed = JSON.parse(raw);
      return parsed == null ? fallback : parsed;
    } catch (_) { return fallback; }
  }

  function writeStorageJson(key, val) {
    try { window.localStorage.setItem(key, JSON.stringify(val)); } catch (_) {}
  }

  function removeStorageKey(key) {
    try { window.localStorage.removeItem(key); } catch (_) {}
  }

  function hasCustomerHint() {
    try {
      return String(document.cookie || "").split(";").some(function (part) {
        return part.trim() === CUSTOMER_HINT_COOKIE + "=1";
      });
    } catch (_) { return false; }
  }

  function clearCustomerHint() {
    cachedCustomerCsrf = null;
    try { document.cookie = CUSTOMER_HINT_COOKIE + "=; Max-Age=0; Path=/; SameSite=Lax"; } catch (_) {}
  }

  function restoreDialogFocus(dlg) {
    if (!dlg || !dlg._odTriggerEl) return;
    var trigger = dlg._odTriggerEl;
    dlg._odTriggerEl = null;
    if (document.contains(trigger) && typeof trigger.focus === "function") {
      trigger.focus();
    }
  }

  function openModalDialog(dlg, trigger) {
    if (!dlg) return;
    dlg._odTriggerEl = trigger || document.activeElement || null;
    if (!dlg.open) {
      if (typeof dlg.showModal === "function") dlg.showModal();
      else {
        dlg.open = true;
        dlg.setAttribute("open", "");
      }
    }
    var focusTarget = dlg.querySelector("[data-od-dialog-close]") || dlg.querySelector("button, a[href], input");
    if (focusTarget && typeof focusTarget.focus === "function") focusTarget.focus();
  }

  function closeModalDialog(dlg) {
    if (!dlg) return;
    if (dlg.open || dlg.hasAttribute("open")) {
      if (typeof dlg.close === "function") dlg.close();
      else {
        dlg.open = false;
        dlg.removeAttribute("open");
      }
    }
    restoreDialogFocus(dlg);
  }

  function wireDialogDismiss(dlg) {
    if (!dlg || dlg._odDismissWired) return;
    dlg._odDismissWired = true;
    dlg.addEventListener("close", function () { restoreDialogFocus(dlg); });
    dlg.addEventListener("click", function (ev) {
      if (ev.target === dlg || (ev.target && ev.target.closest && ev.target.closest("[data-od-dialog-close]"))) {
        closeModalDialog(dlg);
      }
    });
    dlg.addEventListener("keydown", function (ev) {
      if (ev.key === "Escape" && (dlg.open || dlg.hasAttribute("open"))) {
        ev.preventDefault();
        closeModalDialog(dlg);
      }
    });
  }

  async function apiJson(url, opts) {
    var baseOpts = opts || {};
    var reqOpts = Object.assign({ credentials: "same-origin" }, baseOpts);
    reqOpts.headers = Object.assign({ "Content-Type": "application/json" }, baseOpts.headers || {});
    var resp = await fetch(url, reqOpts);
    var text = await resp.text();
    var data = null;
    try { data = text ? JSON.parse(text) : null; } catch (_) { data = null; }
    if (!resp.ok) {
      var msg = (data && (data.error || data.message)) || text || ("HTTP " + resp.status);
      var err = new Error(msg);
      err.status = resp.status;
      err.data = data;
      err.code = (data && data.code) || null;
      throw err;
    }
    return data;
  }

  function formatMinor(minor, cur) {
    if (!cur || typeof cur.code !== "string") return String(minor);
    var d = Math.max(0, Math.min(4, cur.decimal_digits || 0));
    var scale = Math.pow(10, d);
    var abs = Math.abs(Math.trunc(minor || 0));
    var whole = Math.floor(abs / scale);
    var frac = abs % scale;
    var wStr = String(whole).replace(/\B(?=(\d{3})+(?!\d))/g, cur.thousand_sep || ".");
    var num = d > 0 ? wStr + (cur.decimal_sep || ",") + String(frac).padStart(d, "0") : wStr;
    var neg = minor < 0 ? "-" : "";
    return cur.symbol_position === "before" ? neg + cur.symbol + num : neg + num + " " + cur.symbol;
  }

  function clearChildren(node) {
    while (node && node.firstChild) node.removeChild(node.firstChild);
  }

  function appendSvgSafely(container, svgMarkup) {
    if (!container || typeof svgMarkup !== "string" || !svgMarkup.trim()) return false;
    try {
      var doc = new DOMParser().parseFromString(svgMarkup, "image/svg+xml");
      var root = doc && doc.documentElement;
      if (!root || root.nodeName.toLowerCase() !== "svg") return false;
      root.querySelectorAll("script,foreignObject").forEach(function (n) { n.remove(); });
      root.querySelectorAll("*").forEach(function (el) {
        Array.from(el.attributes || []).forEach(function (attr) {
          if (/^on/i.test(attr.name) || (/^(href|xlink:href)$/i.test(attr.name) && /^javascript:/i.test(attr.value.trim()))) {
            el.removeAttribute(attr.name);
          }
        });
      });
      var imported = document.importNode(root, true);
      imported.classList.add("max-w-full", "h-auto");
      container.appendChild(imported);
      return true;
    } catch (_) {
      return false;
    }
  }

  function makeStepButton(text, action, vid, qty, ariaLabel) {
    var b = document.createElement("button");
    b.type = "button";
    b.className = "od-cart-step-btn border border-od-border rounded text-xs";
    b.textContent = text;
    if (ariaLabel) b.setAttribute("aria-label", ariaLabel);
    b.setAttribute("data-od-cart-action", action);
    b.setAttribute("data-variant-id", String(vid));
    if (qty != null) b.setAttribute("data-qty", String(qty));
    return b;
  }

  function buildWidgetCartListItem(item, cur) {
    var li = document.createElement("li");
    li.className = "flex items-center justify-between gap-2 text-sm py-2";
    var left = document.createElement("div");
    left.className = "min-w-0";
    var title = document.createElement("div");
    title.className = "truncate font-medium";
    var suffix = item.variant_title && item.variant_title !== "Default" ? " (" + item.variant_title + ")" : "";
    var fullTitle = item.product_title + suffix;
    if (isSafeUrl(item.product_url)) {
      var link = document.createElement("a");
      link.href = item.product_url;
      link.className = "hover:underline";
      link.textContent = fullTitle;
      title.appendChild(link);
    } else {
      title.textContent = fullTitle;
    }
    var ctrls = document.createElement("div");
    ctrls.className = "inline-flex flex-wrap items-center gap-1 mt-1";
    var pName = item.product_title || "";
    ctrls.appendChild(makeStepButton("-", "dec", item.variant_id, item.qty, lbl("decrease_qty", "Decrease quantity") + (pName ? " " + pName : "")));
    var qSpan = document.createElement("span");
    qSpan.className = "text-xs tabular-nums px-1";
    qSpan.textContent = String(item.qty);
    ctrls.appendChild(qSpan);
    ctrls.appendChild(makeStepButton("+", "inc", item.variant_id, item.qty, lbl("increase_qty", "Increase quantity") + (pName ? " " + pName : "")));
    var remBtn = document.createElement("button");
    remBtn.type = "button";
    remBtn.className = "od-cart-remove-btn text-xs text-od-muted underline ml-1";
    remBtn.textContent = lbl("remove", "Remove");
    remBtn.setAttribute("aria-label", lbl("remove_item", "Remove from cart") + (pName ? " " + pName : ""));
    remBtn.setAttribute("data-od-cart-action", "remove");
    remBtn.setAttribute("data-variant-id", String(item.variant_id));
    ctrls.appendChild(remBtn);
    left.appendChild(title);
    left.appendChild(ctrls);

    var amt = document.createElement("span");
    amt.className = "whitespace-nowrap tabular-nums font-medium";
    amt.textContent = formatMinor(item.line_total_minor, cur);
    li.appendChild(left);
    li.appendChild(amt);
    return li;
  }

  function ensureCartDrawer() {
    var dlg = document.querySelector("dialog.od-cart-drawer");
    if (dlg) return dlg;
    dlg = document.createElement("dialog");
    dlg.className = "od-cart-drawer";
    dlg.setAttribute("aria-labelledby", "od-cart-drawer-title");

    var hdr = document.createElement("div");
    hdr.className = "od-drawer-header";
    var h = document.createElement("h2");
    h.id = "od-cart-drawer-title";
    h.className = "text-lg font-bold";
    h.textContent = lbl("drawer_title", "Your cart");
    var closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "px-2.5 py-1 border border-od-border rounded text-sm";
    closeBtn.setAttribute("data-od-drawer-close", "1");
    closeBtn.setAttribute("aria-label", lbl("close", "Close"));
    closeBtn.textContent = "\u00d7";
    hdr.appendChild(h);
    hdr.appendChild(closeBtn);

    var body = document.createElement("div");
    body.className = "od-drawer-body";
    var list = document.createElement("ul");
    list.className = "divide-y divide-od-border";
    list.setAttribute("data-od-drawer-items", "1");
    body.appendChild(list);

    var ftr = document.createElement("div");
    ftr.className = "od-drawer-footer space-y-3";
    var row = document.createElement("div");
    row.className = "flex justify-between font-bold text-base";
    var tLbl = document.createElement("span");
    tLbl.textContent = lbl("total", "Total");
    var tVal = document.createElement("span");
    tVal.className = "tabular-nums";
    tVal.setAttribute("data-od-drawer-total", "1");
    tVal.textContent = "-";
    row.appendChild(tLbl);
    row.appendChild(tVal);
    var actions = document.createElement("div");
    actions.className = "grid grid-cols-2 gap-2";
    var cartLink = document.createElement("a");
    cartLink.className = "text-center px-3 py-2 border border-od-border rounded text-sm font-medium no-underline";
    cartLink.href = safeUrlOr(shellCfg.cart_url, "/cart");
    cartLink.textContent = lbl("drawer_view_cart", "View cart");
    var chkLink = document.createElement("a");
    chkLink.className = "text-center px-3 py-2 rounded bg-od-primary text-od-primary-text text-sm font-medium no-underline";
    chkLink.href = safeUrlOr(shellCfg.checkout_url, "/checkout");
    chkLink.textContent = lbl("drawer_checkout", "Checkout");
    actions.appendChild(cartLink);
    actions.appendChild(chkLink);
    ftr.appendChild(row);
    ftr.appendChild(actions);

    dlg.appendChild(hdr);
    dlg.appendChild(body);
    dlg.appendChild(ftr);
    document.body.appendChild(dlg);

    dlg.addEventListener("click", function (ev) {
      if (ev.target === dlg || ev.target.closest("[data-od-drawer-close]")) dlg.close();
    });
    return dlg;
  }

  function renderDrawerCart(cart) {
    var dlg = document.querySelector("dialog.od-cart-drawer");
    if (!dlg || !cart) return;
    var list = dlg.querySelector("[data-od-drawer-items]");
    var totalEl = dlg.querySelector("[data-od-drawer-total]");
    if (totalEl) totalEl.textContent = formatMinor(cart.total_minor || 0, cart.currency);
    if (!list) return;
    clearChildren(list);
    var items = Array.isArray(cart.items) ? cart.items : [];
    if (!items.length) {
      var p = document.createElement("li");
      p.className = "text-sm opacity-75 py-6 text-center";
      p.textContent = lbl("drawer_empty", "Your cart is empty.");
      list.appendChild(p);
      return;
    }
    items.forEach(function (item) { list.appendChild(buildWidgetCartListItem(item, cart.currency)); });
  }

  async function openCartDrawer() {
    var dlg = ensureCartDrawer();
    if (!lastCart) {
      try { lastCart = await apiJson("/api/public/commerce/cart", { method: "GET" }); } catch (_) {}
    }
    if (lastCart) renderDrawerCart(lastCart);
    if (!dlg.open && typeof dlg.showModal === "function") dlg.showModal();
  }

  function hasNativeCartUi() {
    return Boolean(document.querySelector("[data-od-cart-badge], [data-od-mini-cart], [data-od-cart-page], [data-od-checkout-form], .od-commerce-order-received, [data-od-account-page]"));
  }

  function isStickyBuyBarVisible() {
    var bar = document.querySelector("[data-od-sticky-buy-bar]");
    return Boolean(bar && bar.offsetParent !== null && window.matchMedia && window.matchMedia("(max-width: 767px)").matches);
  }

  function syncFloatingPill(cart) {
    var existing = document.querySelector("[data-od-floating-cart]");
    if (hasNativeCartUi() || !cart || Number(cart.item_count || 0) <= 0) {
      if (existing) existing.remove();
      return;
    }
    var pill = existing;
    if (!pill) {
      pill = document.createElement("button");
      pill.type = "button";
      pill.className = "od-floating-cart";
      pill.setAttribute("data-od-floating-cart", "1");
      pill.setAttribute("data-od-cart-trigger", "drawer");
      var txt = document.createElement("span");
      txt.textContent = lbl("floating_cart", "Cart");
      var cnt = document.createElement("span");
      cnt.className = "px-2 py-0.5 rounded-full text-xs font-bold bg-white/20 tabular-nums";
      cnt.setAttribute("data-od-floating-count", "1");
      pill.appendChild(txt);
      pill.appendChild(cnt);
      document.body.appendChild(pill);
    }
    var cntEl = pill.querySelector("[data-od-floating-count]");
    if (cntEl) cntEl.textContent = String(cart.item_count || 0);
    pill.hidden = isStickyBuyBarVisible();
  }

  function updateCartWidgets(cart) {
    if (!cart) return;
    lastCart = cart;
    setCartActiveHint(cart.item_count);
    document.querySelectorAll("[data-od-cart-badge-count]").forEach(function (el) {
      el.textContent = String(cart.item_count || 0);
    });
    document.querySelectorAll("[data-od-cart-badge-subtotal]").forEach(function (el) {
      el.textContent = formatMinor(cart.total_minor || 0, cart.currency);
    });
    document.querySelectorAll("[data-od-mini-cart]").forEach(function (box) {
      box.querySelectorAll("[data-od-mini-count]").forEach(function (c) { c.textContent = String(cart.item_count || 0); });
      var totalEl = box.querySelector("[data-od-mini-total]");
      var listEl = box.querySelector("[data-od-mini-items]");
      if (totalEl) totalEl.textContent = formatMinor(cart.total_minor || 0, cart.currency);
      if (listEl) {
        clearChildren(listEl);
        var items = Array.isArray(cart.items) ? cart.items : [];
        if (items.length === 0) {
          var emptyLi = document.createElement("li");
          emptyLi.className = "text-sm opacity-70 py-2";
          emptyLi.textContent = listEl.getAttribute("data-empty-text") || lbl("empty_cart", "Empty cart");
          listEl.appendChild(emptyLi);
        } else {
          items.forEach(function (item) { listEl.appendChild(buildWidgetCartListItem(item, cart.currency)); });
        }
      }
    });
    renderDrawerCart(cart);
    syncFloatingPill(cart);
    updateFreeShippingBars(cart);
  }

  function updateFreeShippingBars(cart) {
    var bars = document.querySelectorAll("[data-od-free-shipping]");
    if (!bars.length) return;
    bars.forEach(function (bar) {
      var threshold = parsePositiveInt(bar.getAttribute("data-threshold-minor"));
      if (!threshold) return;
      var fallbackCur = null;
      try {
        fallbackCur = JSON.parse(bar.getAttribute("data-currency") || "null");
      } catch (_) {}
      var cur = (cart && cart.currency) || fallbackCur;
      var subtotal = Math.max(0, Number(cart && cart.subtotal_minor) || 0);
      var unlocked = subtotal >= threshold;
      var remaining = Math.max(0, threshold - subtotal);
      var pct = Math.max(0, Math.min(100, Math.round((Math.min(subtotal, threshold) * 100) / threshold)));
      var msgEl = bar.querySelector("[data-od-fs-message]");
      if (msgEl) {
        var tpl = unlocked
          ? (bar.getAttribute("data-unlocked-msg") || "")
          : (bar.getAttribute("data-progress-msg") || "");
        msgEl.textContent = unlocked ? tpl : tpl.replace(/\{amount\}/g, formatMinor(remaining, cur));
      }
      var fillEl = bar.querySelector("[data-od-fs-fill]");
      if (fillEl) fillEl.style.width = pct + "%";
      var track = bar.querySelector('[role="progressbar"]');
      if (track) track.setAttribute("aria-valuenow", String(Math.min(subtotal, threshold)));
      bar.classList.toggle("od-fs-unlocked", unlocked);
    });
  }

  window.addEventListener("od:cart-updated", function (ev) {
    updateCartWidgets(ev.detail);
  });

  async function mutateCartQty(variantId, action, currentQty) {
    var cart;
    if (action === "remove") {
      cart = await apiJson("/api/public/commerce/cart/items/" + variantId, { method: "DELETE" });
    } else {
      var nextQty = action === "inc" ? currentQty + 1 : Math.max(0, currentQty - 1);
      cart = await apiJson("/api/public/commerce/cart/items/" + variantId, {
        method: nextQty === 0 ? "DELETE" : "PATCH",
        body: nextQty === 0 ? undefined : JSON.stringify({ qty: nextQty })
      });
    }
    window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
    return cart;
  }

  function initGlobalCartControls() {
    var existingCount = 0;
    var badge = document.querySelector("[data-od-cart-badge-count], [data-od-mini-count]");
    if (badge) existingCount = parseInt(badge.textContent || "0", 10) || 0;
    if (existingCount > 0) setCartActiveHint(existingCount);
    if (document.querySelector(".od-commerce-order-received")) setCartActiveHint(0);

    var hasFreeShip = Boolean(document.querySelector("[data-od-free-shipping]"));
    var hasCartBadge = Boolean(document.querySelector("[data-od-cart-badge], [data-od-mini-cart]"));
    if ((!hasNativeCartUi() || (hasFreeShip && !hasCartBadge)) && readHint() === "1") {
      apiJson("/api/public/commerce/cart", { method: "GET" })
        .then(function (cart) { updateCartWidgets(cart); })
        .catch(function () {});
    }

    window.addEventListener("storage", function (ev) {
      if (ev.key !== CART_HINT_KEY) return;
      if (!ev.newValue) {
        updateCartWidgets({ item_count: 0, items: [], total_minor: 0, subtotal_minor: 0, discount_minor: 0, tax_minor: 0 });
      } else {
        apiJson("/api/public/commerce/cart", { method: "GET" }).then(updateCartWidgets).catch(function () {});
      }
    });

    window.addEventListener("pageshow", function (ev) {
      if (ev.persisted || readHint() === "1") {
        apiJson("/api/public/commerce/cart", { method: "GET" }).then(updateCartWidgets).catch(function () {});
      }
    });

    window.addEventListener("resize", function () {
      var pill = document.querySelector("[data-od-floating-cart]");
      if (pill) pill.hidden = isStickyBuyBarVisible();
    });

    document.addEventListener("click", async function (ev) {
      var quickBtn = ev.target.closest("[data-od-quick-add]");
      if (quickBtn) {
        ev.preventDefault();
        var vid = parseInt(quickBtn.getAttribute("data-od-quick-add") || "0", 10);
        if (!vid) return;
        quickBtn.disabled = true;
        try {
          var cart = await apiJson("/api/public/commerce/cart/items", {
            method: "POST",
            body: JSON.stringify({ variant_id: vid, qty: 1 })
          });
          window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
          await openCartDrawer();
        } catch (_) {
        } finally {
          quickBtn.disabled = false;
        }
        return;
      }

      var drawerTrigger = ev.target.closest('[data-od-cart-trigger="drawer"]');
      if (drawerTrigger) {
        ev.preventDefault();
        openCartDrawer();
        return;
      }

      var miniToggle = ev.target.closest("[data-od-mini-cart-toggle]");
      if (miniToggle) {
        var box = miniToggle.closest("[data-od-mini-cart]");
        var panel = box && box.querySelector("[data-od-mini-cart-panel]");
        if (panel) {
          var nextOpen = panel.hidden;
          panel.hidden = !nextOpen;
          miniToggle.setAttribute("aria-expanded", nextOpen ? "true" : "false");
        }
        return;
      }

      if (!ev.target.closest("[data-od-mini-cart]")) {
        document.querySelectorAll("[data-od-mini-cart-panel]").forEach(function (p) {
          if (!p.hidden) {
            p.hidden = true;
            var t = p.closest("[data-od-mini-cart]") && p.closest("[data-od-mini-cart]").querySelector("[data-od-mini-cart-toggle]");
            if (t) t.setAttribute("aria-expanded", "false");
          }
        });
      }

      var actionBtn = ev.target.closest("[data-od-cart-action]");
      if (actionBtn && !actionBtn.closest("[data-od-cart-page]")) {
        var vidNum = parseInt(actionBtn.getAttribute("data-variant-id") || "0", 10);
        var act = actionBtn.getAttribute("data-od-cart-action");
        var qtyNum = parseInt(actionBtn.getAttribute("data-qty") || "1", 10);
        if (!vidNum || !act) return;
        actionBtn.disabled = true;
        try { await mutateCartQty(vidNum, act, qtyNum); } catch (_) { actionBtn.disabled = false; }
      }
    });
  }

  function bindBuyBoxController(box, initialPayload, ctrlOpts) {
    var cOpts = ctrlOpts || {};
    var variants = Array.isArray(initialPayload && initialPayload.variants) ? initialPayload.variants : [];
    var currency = (initialPayload && initialPayload.currency) || null;
    if (!variants.length) return null;

    var selectedVariant = variants.find(function (v) { return v.is_default; }) || variants[0];
    var selectedOpts = [selectedVariant.option1 || null, selectedVariant.option2 || null, selectedVariant.option3 || null];
    var stickyBar = box.querySelector("[data-od-sticky-buy-bar]");

    function optionHasInStockVariant(idx, val) {
      return variants.some(function (v) {
        if (!v.in_stock) return false;
        var opts = [v.option1 || null, v.option2 || null, v.option3 || null];
        if (opts[idx] !== val) return false;
        for (var i = 0; i < 3; i++) {
          if (i !== idx && selectedOpts[i] != null && opts[i] !== selectedOpts[i]) return false;
        }
        return true;
      });
    }

    function syncOptionButtons() {
      box.querySelectorAll("[data-od-opt-idx]").forEach(function (btn) {
        var idx = parseInt(btn.getAttribute("data-od-opt-idx") || "0", 10);
        var val = btn.getAttribute("data-od-opt-val") || "";
        var active = selectedOpts[idx] === val;
        var available = optionHasInStockVariant(idx, val);
        btn.setAttribute("aria-pressed", active ? "true" : "false");
        btn.classList.toggle("od-opt-active", active);
        btn.classList.toggle("od-opt-unavailable", !available);
        btn.setAttribute("aria-disabled", available ? "false" : "true");
      });
    }

    function syncFlashSaleStrip() {
      var fsStrip = box.querySelector("[data-od-flash-sale-strip]");
      if (!fsStrip) return;
      var fs = selectedVariant && selectedVariant.active_flash_sale ? selectedVariant.active_flash_sale : null;
      var fsName = fsStrip.querySelector("[data-od-flash-sale-name]");
      var fsTime = fsStrip.querySelector("[data-od-countdown-end]");
      var fsQuota = fsStrip.querySelector("[data-od-flash-sale-quota]");
      if (fs && fs.ends_at) {
        fsStrip.hidden = false;
        if (fsName) fsName.textContent = fs.campaign_name || lbl("flash_sale", "Flash Sale");
        if (fsTime) {
          fsTime.removeAttribute("data-od-countdown-expired");
          fsTime.hidden = false;
          fsTime.setAttribute("datetime", fs.ends_at);
          fsTime.setAttribute("data-od-countdown-end", fs.ends_at);
          fsTime.setAttribute("data-regular-price", fs.regular_price_formatted || "");
        }
        if (fsQuota) {
          var rem = fs.quota_remaining != null ? fs.quota_remaining : 0;
          var tot = fs.quota_total != null ? fs.quota_total : 0;
          fsQuota.textContent = tot > 0
            ? (String(rem) + "/" + String(tot))
            : lbl("flash_sale_quota_left", "{count} left").replace("{count}", String(rem));
        }
        countdownTickFn();
      } else {
        fsStrip.hidden = true;
        if (fsTime) {
          fsTime.removeAttribute("data-od-countdown-expired");
          fsTime.setAttribute("data-od-countdown-end", "");
          fsTime.textContent = "";
          fsTime.hidden = true;
        }
        if (fsQuota) fsQuota.textContent = "";
      }
    }

    function applyVariant(userInitiated) {
      selectedVariant = variants.find(function (v) {
        return (v.option1 || null) === selectedOpts[0]
          && (v.option2 || null) === selectedOpts[1]
          && (v.option3 || null) === selectedOpts[2];
      }) || null;
      syncOptionButtons();

      var priceEl = box.querySelector("[data-od-price]");
      var stickyPriceEl = box.querySelector("[data-od-sticky-price]");
      var cmpEl = box.querySelector("[data-od-compare-at]");
      var discEl = box.querySelector("[data-od-discount]");
      var skuEl = box.querySelector("[data-od-sku]");
      var stockEl = box.querySelector("[data-od-stock]");
      var addBtn = box.querySelector("[data-od-add-to-cart]");
      var buyNowBtn = box.querySelector("[data-od-buy-now]");
      var stAddBtn = box.querySelector("[data-od-sticky-add]");
      var stBuyNowBtn = box.querySelector("[data-od-sticky-buy-now]");
      var qtyInput = box.querySelector("[data-od-qty]");
      var wlToggle = box.querySelector("[data-od-wishlist-toggle]");

      if (!selectedVariant) {
        if (skuEl) skuEl.textContent = "-";
        if (cmpEl) cmpEl.hidden = true;
        if (discEl) discEl.hidden = true;
        if (stockEl) stockEl.textContent = stockEl.getAttribute("data-unavailable") || lbl("unavailable", "Unavailable");
        if (wlToggle) {
          wlToggle.removeAttribute("data-variant-id");
          if (wishlistCtrl) wishlistCtrl.syncUi();
        }
        syncFlashSaleStrip();
        [addBtn, buyNowBtn, stAddBtn, stBuyNowBtn].forEach(function (b) { if (b) b.disabled = true; });
        return;
      }

      var priceTxt = selectedVariant.price_formatted || formatMinor(selectedVariant.price_minor, currency);
      if (priceEl) priceEl.textContent = priceTxt;
      if (stickyPriceEl) stickyPriceEl.textContent = priceTxt;
      if (cmpEl) {
        if (selectedVariant.compare_at_minor) {
          cmpEl.textContent = selectedVariant.compare_at_formatted || formatMinor(selectedVariant.compare_at_minor, currency);
          cmpEl.hidden = false;
        } else {
          cmpEl.hidden = true;
        }
      }
      if (discEl) {
        if (selectedVariant.discount_percent) {
          discEl.textContent = "-" + selectedVariant.discount_percent + "%";
          discEl.hidden = false;
        } else {
          discEl.hidden = true;
        }
      }
      if (skuEl) skuEl.textContent = selectedVariant.sku || "-";
      if (stockEl) {
        stockEl.textContent = selectedVariant.in_stock
          ? (stockEl.getAttribute("data-in-stock") || lbl("in_stock", "In stock"))
          : (stockEl.getAttribute("data-out-of-stock") || lbl("out_of_stock", "Out of stock"));
      }
      if (qtyInput) {
        var maxQty = selectedVariant.track_inventory ? Math.max(1, Number(selectedVariant.available_qty || 1)) : 999;
        qtyInput.max = String(maxQty);
        if (parseInt(qtyInput.value || "1", 10) > maxQty) qtyInput.value = String(maxQty);
      }
      if (wlToggle) {
        wlToggle.setAttribute("data-variant-id", String(selectedVariant.id));
        if (wishlistCtrl) wishlistCtrl.syncUi();
      }
      syncFlashSaleStrip();
      var dis = !selectedVariant.in_stock;
      [addBtn, buyNowBtn, stAddBtn, stBuyNowBtn].forEach(function (b) { if (b) b.disabled = dis; });
      if (userInitiated && selectedVariant.image_url && isSafeUrl(selectedVariant.image_url)) {
        var mainImg = typeof cOpts.resolveMainImg === "function" ? cOpts.resolveMainImg() : null;
        if (!mainImg) {
          var eid = box.getAttribute("data-entry-id");
          var gal = eid ? document.querySelector('[data-od-product-gallery][data-entry-id="' + eid + '"]') : document.querySelector("[data-od-product-gallery]");
          mainImg = gal && gal.querySelector("[data-od-gallery-main]");
        }
        if (mainImg) mainImg.setAttribute("src", selectedVariant.image_url);
      }
    }

    async function handleAdd(redirectCheckout) {
      if (!selectedVariant || !selectedVariant.in_stock) return;
      var qtyInput = box.querySelector("[data-od-qty]");
      var qty = qtyInput ? Math.max(1, parseInt(qtyInput.value || "1", 10) || 1) : 1;
      var msgEl = box.querySelector("[data-od-buy-msg]");
      var addBtn = box.querySelector("[data-od-add-to-cart]");
      var buyNowBtn = box.querySelector("[data-od-buy-now]");
      var stAddBtn = box.querySelector("[data-od-sticky-add]");
      var stBuyNowBtn = box.querySelector("[data-od-sticky-buy-now]");
      [addBtn, buyNowBtn, stAddBtn, stBuyNowBtn].forEach(function (b) { if (b) b.disabled = true; });
      try {
        var cart = await apiJson("/api/public/commerce/cart/items", {
          method: "POST",
          body: JSON.stringify({ variant_id: selectedVariant.id, qty: qty })
        });
        window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
        if (redirectCheckout) {
          window.location.assign(safeUrlOr(shellCfg.checkout_url, "/checkout"));
          return;
        }
        if (msgEl && addBtn) msgEl.textContent = addBtn.getAttribute("data-added-text") || lbl("added_to_cart", "Added to cart");
      } catch (err) {
        if (msgEl) msgEl.textContent = err.message;
      } finally {
        var dis = !selectedVariant || !selectedVariant.in_stock;
        [addBtn, buyNowBtn, stAddBtn, stBuyNowBtn].forEach(function (b) { if (b) b.disabled = dis; });
      }
    }

    box.addEventListener("click", function (ev) {
      var optBtn = ev.target.closest("[data-od-opt-idx]");
      if (optBtn) {
        var idx = parseInt(optBtn.getAttribute("data-od-opt-idx") || "0", 10);
        selectedOpts[idx] = optBtn.getAttribute("data-od-opt-val") || null;
        applyVariant(true);
        return;
      }
      var stepBtn = ev.target.closest("[data-od-qty-step]");
      if (stepBtn) {
        var delta = parseInt(stepBtn.getAttribute("data-od-qty-step") || "0", 10);
        var qtyEl = box.querySelector("[data-od-qty]");
        if (qtyEl) {
          var maxVal = parseInt(qtyEl.max || "999", 10) || 999;
          var next = Math.max(1, Math.min(maxVal, (parseInt(qtyEl.value || "1", 10) || 1) + delta));
          qtyEl.value = String(next);
        }
        return;
      }
      if (ev.target.closest("[data-od-add-to-cart]") || ev.target.closest("[data-od-sticky-add]")) {
        ev.preventDefault();
        handleAdd(false);
        return;
      }
      if (ev.target.closest("[data-od-buy-now]") || ev.target.closest("[data-od-sticky-buy-now]")) {
        ev.preventDefault();
        handleAdd(true);
      }
    });

    if (stickyBar) syncFloatingPill(lastCart);
    applyVariant(false);
    return {
      updatePayload: function (nextPayload) {
        var nextVars = Array.isArray(nextPayload && nextPayload.variants) ? nextPayload.variants : [];
        if (!nextVars.length) return;
        variants = nextVars;
        currency = (nextPayload && nextPayload.currency) || currency;
        var kept = selectedVariant ? variants.find(function (v) { return v.id === selectedVariant.id; }) : null;
        var fallback = kept || variants.find(function (v) { return v.is_default; }) || variants[0];
        selectedOpts = [fallback.option1 || null, fallback.option2 || null, fallback.option3 || null];
        applyVariant(false);
      }
    };
  }

  function initBuyBox(box) {
    var jsonEl = box.querySelector(".od-product-variants-json");
    if (!jsonEl) return;
    var payload;
    try { payload = JSON.parse(jsonEl.textContent || "{}"); } catch (_) { return; }
    var ctrl = bindBuyBoxController(box, payload, {});
    if (!ctrl) return;
    var eid = parsePositiveInt(box.getAttribute("data-entry-id"));
    if (eid) {
      box._odRefreshProduct = async function () {
        if (box._odRefreshing) return;
        box._odRefreshing = true;
        try {
          var out = await apiJson("/api/public/commerce/products/" + eid + "?locale=" + encodeURIComponent(currentLocale()), { method: "GET" });
          if (out && out.product) {
            ctrl.updatePayload({ currency: out.product.currency, variants: out.product.variants });
          }
        } catch (_) {
        } finally {
          box._odRefreshing = false;
        }
      };
    }
  }

  function ensureLightboxDialog() {
    var dlg = document.querySelector("dialog[data-od-gallery-lightbox]");
    if (dlg) return dlg;
    dlg = document.createElement("dialog");
    dlg.className = "od-gallery-lightbox";
    dlg.setAttribute("data-od-gallery-lightbox", "1");

    var bar = document.createElement("div");
    bar.className = "flex items-center justify-between gap-2 px-4 py-2 border-b border-od-border";
    var counter = document.createElement("span");
    counter.className = "text-xs text-od-muted tabular-nums";
    counter.setAttribute("data-od-lb-counter", "1");
    var ctrls = document.createElement("div");
    ctrls.className = "flex items-center gap-2";
    var prevBtn = document.createElement("button");
    prevBtn.type = "button";
    prevBtn.className = "px-2.5 py-1 border border-od-border rounded text-sm";
    prevBtn.setAttribute("data-od-lb-prev", "1");
    prevBtn.setAttribute("aria-label", lbl("prev", "Previous"));
    prevBtn.textContent = "\u2039";
    var nextBtn = document.createElement("button");
    nextBtn.type = "button";
    nextBtn.className = "px-2.5 py-1 border border-od-border rounded text-sm";
    nextBtn.setAttribute("data-od-lb-next", "1");
    nextBtn.setAttribute("aria-label", lbl("next", "Next"));
    nextBtn.textContent = "\u203a";
    var closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "px-2.5 py-1 border border-od-border rounded text-sm";
    closeBtn.setAttribute("data-od-lb-close", "1");
    closeBtn.setAttribute("aria-label", lbl("close", "Close"));
    closeBtn.textContent = "\u00d7";
    ctrls.appendChild(prevBtn);
    ctrls.appendChild(nextBtn);
    ctrls.appendChild(closeBtn);
    bar.appendChild(counter);
    bar.appendChild(ctrls);

    var stage = document.createElement("div");
    stage.className = "p-4 flex items-center justify-center bg-od-surface-alt overflow-auto";
    var img = document.createElement("img");
    img.className = "max-h-[75dvh] max-w-full object-contain rounded";
    img.setAttribute("data-od-lb-img", "1");
    img.alt = "";
    stage.appendChild(img);
    dlg.appendChild(bar);
    dlg.appendChild(stage);
    document.body.appendChild(dlg);

    var state = { urls: [], idx: 0 };
    function show(idx) {
      if (!state.urls.length) return;
      state.idx = (idx + state.urls.length) % state.urls.length;
      img.src = safeUrlOr(state.urls[state.idx], "");
      counter.textContent = (state.idx + 1) + " / " + state.urls.length;
      prevBtn.hidden = state.urls.length <= 1;
      nextBtn.hidden = state.urls.length <= 1;
    }
    dlg._openWith = function (urls, activeSrc) {
      state.urls = (urls || []).filter(isSafeUrl);
      if (!state.urls.length) return;
      var i = state.urls.indexOf(activeSrc);
      show(i >= 0 ? i : 0);
      if (!dlg.open && typeof dlg.showModal === "function") dlg.showModal();
    };
    dlg.addEventListener("click", function (ev) {
      if (ev.target === dlg || ev.target.closest("[data-od-lb-close]")) dlg.close();
      else if (ev.target.closest("[data-od-lb-prev]")) show(state.idx - 1);
      else if (ev.target.closest("[data-od-lb-next]")) show(state.idx + 1);
    });
    dlg.addEventListener("keydown", function (ev) {
      if (!dlg.open) return;
      if (ev.key === "ArrowLeft") { ev.preventDefault(); show(state.idx - 1); }
      else if (ev.key === "ArrowRight") { ev.preventDefault(); show(state.idx + 1); }
    });
    return dlg;
  }

  function initGalleries() {
    document.querySelectorAll("[data-od-product-gallery]").forEach(function (gal) {
      var mainImg = gal.querySelector("[data-od-gallery-main]");
      function collectUrls() {
        var script = gal.querySelector("script[data-od-gallery-images]");
        if (script) {
          try {
            var arr = JSON.parse(script.textContent || "[]");
            if (Array.isArray(arr) && arr.length) return arr;
          } catch (_) {}
        }
        var thumbs = Array.from(gal.querySelectorAll("[data-od-gallery-thumb]")).map(function (t) { return t.getAttribute("data-src"); }).filter(Boolean);
        if (thumbs.length) return thumbs;
        var cur = mainImg && mainImg.getAttribute("src");
        return cur ? [cur] : [];
      }
      gal.addEventListener("click", function (ev) {
        var thumb = ev.target.closest("[data-od-gallery-thumb]");
        if (thumb && mainImg) {
          var src = thumb.getAttribute("data-src");
          if (isSafeUrl(src)) {
            mainImg.setAttribute("src", src);
            gal.querySelectorAll("[data-od-gallery-thumb]").forEach(function (t) {
              var active = t === thumb;
              t.classList.toggle("od-thumb-active", active);
              if (active) t.setAttribute("aria-current", "true");
              else t.removeAttribute("aria-current");
            });
          }
          return;
        }
        var openTrigger = ev.target.closest("[data-od-gallery-zoom], [data-od-gallery-main]");
        if (openTrigger && gal.getAttribute("data-lightbox") === "1" && mainImg) {
          var urls = collectUrls();
          var activeSrc = mainImg.getAttribute("src");
          if (isSafeUrl(activeSrc) && urls.indexOf(activeSrc) < 0) {
            urls = [activeSrc].concat(urls);
          }
          if (urls.length) ensureLightboxDialog()._openWith(urls, activeSrc);
        }
      });
    });
  }

  function initProductSliders() {
    var reducedMotion =
      window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    var scrollBehavior = reducedMotion ? "auto" : "smooth";
    var loc = (
      (shellCfg && shellCfg.locale) ||
      (document.documentElement && document.documentElement.lang) ||
      "en"
    ).toLowerCase();
    var slidePrefix = loc.indexOf("vi") === 0 ? "Trang " : "Slide ";
    document.querySelectorAll(".od-product-list, .od-product-categories").forEach(function (sec) {
      var track = sec.querySelector("[data-od-product-slider]");
      if (!track || (track.dataset && track.dataset.odSliderInit === "1")) return;
      if (track.dataset) track.dataset.odSliderInit = "1";
      var loop = track.getAttribute("data-loop") === "true";
      var autoplaySec = parseInt(track.getAttribute("data-autoplay") || "0", 10) || 0;
      var dotsHost = sec.querySelector("[data-od-slider-dots]");
      var timer = null;
      var ended = false;

      function stepPx() {
        return Math.max(240, Math.round(track.clientWidth * 0.8));
      }

      function scrollDir(forward) {
        ended = false;
        var maxScroll = Math.max(0, track.scrollWidth - track.clientWidth);
        if (loop && maxScroll > 2) {
          if (forward && track.scrollLeft >= maxScroll - 4) {
            track.scrollTo({ left: 0, behavior: scrollBehavior });
            return;
          }
          if (!forward && track.scrollLeft <= 4) {
            track.scrollTo({ left: maxScroll, behavior: scrollBehavior });
            return;
          }
        }
        track.scrollBy({ left: forward ? stepPx() : -stepPx(), behavior: scrollBehavior });
      }

      function syncDots() {
        if (!dotsHost) return;
        var maxScroll = Math.max(0, track.scrollWidth - track.clientWidth);
        var pages =
          maxScroll <= 2
            ? 1
            : Math.max(1, Math.ceil(track.scrollWidth / Math.max(1, track.clientWidth)));
        if (dotsHost.children.length !== pages) {
          dotsHost.innerHTML = "";
          if (pages <= 1) return;
          for (var i = 0; i < pages; i++) {
            var btn = document.createElement("button");
            btn.type = "button";
            btn.className = "od-slider-dot";
            btn.setAttribute("aria-label", slidePrefix + (i + 1));
            (function (idx) {
              btn.addEventListener("click", function () {
                ended = false;
                var curMax = Math.max(0, track.scrollWidth - track.clientWidth);
                var target = pages > 1 ? Math.round((idx / (pages - 1)) * curMax) : 0;
                track.scrollTo({ left: target, behavior: scrollBehavior });
              });
            })(i);
            dotsHost.appendChild(btn);
          }
        }
        var activeIdx =
          maxScroll > 0 && pages > 1
            ? Math.min(pages - 1, Math.max(0, Math.round((track.scrollLeft / maxScroll) * (pages - 1))))
            : 0;
        Array.prototype.forEach.call(dotsHost.children, function (el, idx) {
          if (idx === activeIdx) el.setAttribute("aria-current", "true");
          else el.removeAttribute("aria-current");
        });
      }

      sec.addEventListener("click", function (ev) {
        var prev = ev.target.closest("[data-od-slider-prev]");
        var next = ev.target.closest("[data-od-slider-next]");
        if (!prev && !next) return;
        scrollDir(!!next);
      });

      if (dotsHost) {
        syncDots();
        track.addEventListener("scroll", syncDots, { passive: true });
        window.addEventListener("resize", syncDots, { passive: true });
      }

      if (autoplaySec > 0 && !reducedMotion) {
        var stop = function () {
          if (timer) {
            clearInterval(timer);
            timer = null;
          }
        };
        var start = function () {
          if (ended && !loop) return;
          stop();
          timer = setInterval(function () {
            var maxScroll = Math.max(0, track.scrollWidth - track.clientWidth);
            if (track.scrollLeft >= maxScroll - 4) {
              if (loop) {
                track.scrollTo({ left: 0, behavior: scrollBehavior });
              } else {
                ended = true;
                stop();
              }
            } else {
              track.scrollBy({ left: stepPx(), behavior: scrollBehavior });
            }
          }, autoplaySec * 1000);
        };
        sec.addEventListener("mouseenter", stop);
        sec.addEventListener("mouseleave", start);
        sec.addEventListener("focusin", stop);
        sec.addEventListener("focusout", start);
        start();
      }
    });
  }

  function applyCartPageDom(root, cart) {
    if (!root || !cart) return;
    var body = root.querySelector("[data-od-cart-body]");
    var emptyBox = root.querySelector("[data-od-cart-empty]");
    var itemsWrap = root.querySelector("[data-od-cart-items]");
    var items = Array.isArray(cart.items) ? cart.items : [];

    if (itemsWrap) {
      var present = {};
      items.forEach(function (item) {
        present[String(item.variant_id)] = true;
        var row = itemsWrap.querySelector('[data-od-cart-row="' + item.variant_id + '"]');
        if (row) {
          var qtyEl = row.querySelector("[data-od-cart-row-qty]");
          if (qtyEl) qtyEl.textContent = String(item.qty);
          var totEl = row.querySelector("[data-od-cart-row-total]");
          if (totEl) totEl.textContent = formatMinor(item.line_total_minor, cart.currency);
          row.querySelectorAll("[data-od-cart-action]").forEach(function (b) {
            b.setAttribute("data-qty", String(item.qty));
          });
        }
      });
      itemsWrap.querySelectorAll("[data-od-cart-row]").forEach(function (row) {
        var vid = row.getAttribute("data-od-cart-row");
        if (!present[vid]) row.remove();
      });
    }

    var subEl = root.querySelector("[data-od-cart-subtotal]");
    var discRow = root.querySelector("[data-od-cart-discount-row]");
    var discEl = root.querySelector("[data-od-cart-discount]");
    var taxRow = root.querySelector("[data-od-cart-tax-row]");
    var taxEl = root.querySelector("[data-od-cart-tax]");
    var totEl = root.querySelector("[data-od-cart-total]");
    var cpnBox = root.querySelector("[data-od-coupon-box]");
    var cpnCode = root.querySelector("[data-od-coupon-code]");

    if (subEl) subEl.textContent = formatMinor(cart.subtotal_minor || 0, cart.currency);
    if (discEl) discEl.textContent = "-" + formatMinor(cart.discount_minor || 0, cart.currency);
    if (discRow) discRow.hidden = !(Number(cart.discount_minor || 0) > 0);
    if (taxEl) taxEl.textContent = formatMinor(cart.tax_minor || 0, cart.currency);
    if (taxRow) taxRow.hidden = !(Number(cart.tax_minor || 0) > 0);
    if (totEl) totEl.textContent = formatMinor(cart.total_minor || 0, cart.currency);
    if (cpnCode) cpnCode.textContent = cart.coupon_code || "";
    if (cpnBox) cpnBox.hidden = !cart.coupon_code;
    if (body) body.hidden = items.length === 0;
    if (emptyBox) emptyBox.hidden = items.length > 0;
    root.setAttribute("data-cart-empty", items.length === 0 ? "1" : "0");
  }

  function initCartPage() {
    var root = document.querySelector("[data-od-cart-page]");
    if (!root) return;
    var managed = root.hasAttribute("data-od-transaction");
    var changing = false;
    function begin(message) {
      if (!managed) return;
      changing = true;
      if (message) message.textContent = root.dataset.working;
    }
    function done(message) {
      if (managed && message) message.textContent = root.dataset.cartUpdated;
    }
    window.addEventListener("od:cart-updated", function (ev) {
      applyCartPageDom(root, ev.detail);
    });
    root.addEventListener("click", async function (ev) {
      var btn = ev.target.closest("[data-od-cart-action]");
      if (!btn || changing) return;
      var vid = parseInt(btn.getAttribute("data-variant-id") || "0", 10);
      var action = btn.getAttribute("data-od-cart-action");
      var cur = parseInt(btn.getAttribute("data-qty") || "1", 10);
      var expectRemove = action === "remove" || (action === "dec" && cur <= 1);
      var prevRows = expectRemove ? Array.from(root.querySelectorAll("[data-od-cart-row]")) : [];
      var removedRow = expectRemove ? btn.closest("[data-od-cart-row]") : null;
      var removedIdx = removedRow ? prevRows.indexOf(removedRow) : -1;
      var msgEl = root.querySelector("[data-od-cart-msg]");
      btn.disabled = true;
      begin(msgEl);
      try {
        await mutateCartQty(vid, action, cur);
        done(msgEl);
        if (expectRemove && removedIdx >= 0) {
          var nextRows = Array.from(root.querySelectorAll("[data-od-cart-row]"));
          if (nextRows.length > 0) {
            var targetRow = nextRows[Math.min(removedIdx, nextRows.length - 1)];
            var targetBtn = targetRow && targetRow.querySelector(".od-cart-remove-btn, [data-od-cart-action]");
            if (targetBtn && typeof targetBtn.focus === "function") targetBtn.focus();
          } else {
            var emptyFocus = root.querySelector("[data-od-cart-empty-focus]") || root.querySelector("[data-od-cart-empty] a[href]");
            if (emptyFocus && typeof emptyFocus.focus === "function") emptyFocus.focus();
          }
        }
      } catch (err) {
        if (msgEl) msgEl.textContent = err.message;
      } finally {
        changing = false;
        if (document.contains(btn)) btn.disabled = false;
      }
    });

    var couponForm = root.querySelector("[data-od-coupon-form]");
    if (couponForm) {
      couponForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        if (changing) return;
        var msgEl = root.querySelector("[data-od-coupon-status]") || root.querySelector("[data-od-cart-msg]");
        var input = couponForm.querySelector('[name="code"]');
        if (managed && input) input.removeAttribute("aria-invalid");
        var submitBtn = couponForm.querySelector('[type="submit"]');
        var code = (couponForm.querySelector('[name="code"]') || {}).value || "";
        if (submitBtn) submitBtn.disabled = true;
        begin(msgEl);
        try {
          var cart = await apiJson("/api/public/commerce/cart/coupon", {
            method: "POST",
            body: JSON.stringify({ code: code.trim() || null })
          });
          window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
          done(msgEl);
        } catch (err) {
          if (managed && input) { input.setAttribute("aria-invalid", "true"); input.focus(); }
          if (msgEl) msgEl.textContent = err.message;
        } finally {
          changing = false;
          if (submitBtn) submitBtn.disabled = false;
        }
      });
    }
    var clearBtn = root.querySelector("[data-od-coupon-clear]");
    if (clearBtn) {
      clearBtn.addEventListener("click", async function () {
        var msgEl = root.querySelector("[data-od-cart-msg]");
        if (changing) return;
        begin(msgEl);
        clearBtn.disabled = true;
        try {
          var cart = await apiJson("/api/public/commerce/cart/coupon", {
            method: "POST",
            body: JSON.stringify({ code: null })
          });
          window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
          done(msgEl);
        } catch (err) {
          if (msgEl) msgEl.textContent = err.message;
        } finally {
          changing = false;
          clearBtn.disabled = false;
        }
      });
    }
  }

  // A form is usable only after its submit handler has been installed.
  function enableManagedForm(form) {
    if (!form || !form.hasAttribute("data-od-managed-form")) return;
    form.querySelectorAll("[data-od-await-js]").forEach(function (control) {
      control.disabled = false;
      control.removeAttribute("data-od-await-js");
    });
    var hint = form.querySelector("[data-od-js-required]");
    if (hint) hint.hidden = true;
  }

  function initCheckoutPage() {
    var form = document.querySelector("[data-od-checkout-form]");
    if (!form) return;
    var idempKey = genUuid();
    var msgEl = form.querySelector("[data-od-checkout-msg]");
    var countrySel = form.querySelector('[name="country_code"]');
    form.querySelectorAll("[data-od-saved-address-btn]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var setVal = function (n, v) {
          var el = form.querySelector('[name="' + n + '"]');
          if (el && v != null) el.value = v;
        };
        setVal("customer_name", btn.getAttribute("data-name") || "");
        setVal("customer_phone", btn.getAttribute("data-phone") || "");
        setVal("address_line1", btn.getAttribute("data-line1") || "");
        setVal("ward_or_district", btn.getAttribute("data-ward") || "");
        setVal("city_or_province", btn.getAttribute("data-city") || "");
        if (countrySel && btn.getAttribute("data-country")) {
          countrySel.value = btn.getAttribute("data-country");
          countrySel.dispatchEvent(new Event("change"));
        }
      });
    });
    var ratesWrap = form.querySelector("[data-od-shipping-rates]");
    var summaryBox = form.querySelector("[data-od-checkout-summary]");
    var summaryCur = null;
    if (summaryBox) {
      try { summaryCur = JSON.parse(summaryBox.getAttribute("data-currency") || "null"); } catch (_) { summaryCur = null; }
    }
    function computeShippingAmt() {
      if (!summaryBox) return 0;
      var reqShip = summaryBox.getAttribute("data-requires-shipping") === "1";
      var checked = ratesWrap ? ratesWrap.querySelector('input[name="shipping_rate_id"]:checked') : null;
      return reqShip && checked ? (parseInt(checked.getAttribute("data-od-rate-amount") || "0", 10) || 0) : 0;
    }
    function computeExpectedTotalMinor() {
      if (!summaryBox) return null;
      var rawBase = summaryBox.getAttribute("data-base-total");
      if (rawBase == null || rawBase === "") return null;
      var baseTotal = parseInt(rawBase, 10);
      if (!Number.isFinite(baseTotal)) return null;
      return baseTotal + computeShippingAmt();
    }
    function syncSummaryTotals() {
      if (!summaryBox) return;
      var shipEl = summaryBox.querySelector("[data-od-summary-shipping]");
      var totalEl = summaryBox.querySelector("[data-od-summary-total]");
      var reqShip = summaryBox.getAttribute("data-requires-shipping") === "1";
      var baseTotal = parseInt(summaryBox.getAttribute("data-base-total") || "0", 10) || 0;
      var shipAmt = computeShippingAmt();
      if (shipEl && reqShip && summaryCur) shipEl.textContent = formatMinor(shipAmt, summaryCur);
      if (totalEl && summaryCur) totalEl.textContent = formatMinor(baseTotal + shipAmt, summaryCur);
    }
    if (ratesWrap) {
      ratesWrap.addEventListener("change", syncSummaryTotals);
      syncSummaryTotals();
    }
    var core = form.closest('[data-od-transaction="checkout"]');
    var submitBtn = form.querySelector('[type="submit"]');
    var retry = form.querySelector("[data-od-quote-retry]");
    var status = form.querySelector("[data-od-quote-status]");
    var generation = 0;
    var submitting = false;
    var quotedCountry = ratesWrap && ratesWrap.dataset.country || (countrySel && countrySel.value);

    function validQuote() {
      return !core || !ratesWrap || !!(countrySel && quotedCountry === countrySel.value &&
        ratesWrap.querySelector('input[name="shipping_rate_id"]:checked:not(:disabled)'));
    }

    function showQuoteState(pending) {
      if (!core || !ratesWrap) return;
      var ready = validQuote();
      if (submitBtn) submitBtn.disabled = submitting || !ready;
      if (retry) retry.hidden = pending || ready;
      if (status) status.textContent = ready ? "" :
        (pending ? core.dataset.ratesPending : core.dataset.ratesFailed);
      ratesWrap.setAttribute("aria-busy", String(pending));
    }

    async function refreshRates() {
      if (submitting || !countrySel || !ratesWrap) return;
      var country = countrySel.value;
      var request = ++generation;
      quotedCountry = null;
      if (core) {
        ratesWrap.querySelectorAll("input").forEach(function (input) {
          input.checked = false;
          input.disabled = true;
        });
        showQuoteState(true);
      }
      try {
        var quote = await apiJson("/api/public/commerce/shipping-quote", {
          method: "POST",
          body: JSON.stringify({country_code: country, locale: shellCfg.locale || null})
        });
        if (request !== generation || countrySel.value !== country) return;
        clearChildren(ratesWrap);
        (quote.rates || []).forEach(function (r, idx) {
          var lblEl = document.createElement("label");
          lblEl.className = "od-choice-card";
          var left = document.createElement("span");
          left.className = "flex items-center gap-2";
          var inp = document.createElement("input");
          inp.type = "radio";
          inp.name = "shipping_rate_id";
          inp.value = String(r.rate_id);
          inp.setAttribute("data-od-rate-amount", String(r.amount_minor || 0));
          if (idx === 0) inp.checked = true;
          var title = document.createElement("span");
          title.textContent = r.label;
          left.appendChild(inp);
          left.appendChild(title);
          var fee = document.createElement("span");
          fee.className = "font-medium whitespace-nowrap tabular-nums";
          fee.textContent = summaryCur ? formatMinor(r.amount_minor || 0, summaryCur) : String(r.amount_minor || 0);
          lblEl.appendChild(left);
          lblEl.appendChild(fee);
          ratesWrap.appendChild(lblEl);
        });
        quotedCountry = country;
        if (validQuote()) syncSummaryTotals();
      } catch (err) {
        if (request === generation && !core && msgEl) msgEl.textContent = err.message;
      } finally {
        if (request === generation) showQuoteState(false);
      }
    }
    if (countrySel && ratesWrap) countrySel.addEventListener("change", refreshRates);
    if (retry) retry.addEventListener("click", refreshRates);
    var frozen = [];
    form.addEventListener("submit", async function (ev) {
      ev.preventDefault();
      if (submitting) return;
      if (!validQuote()) { showQuoteState(false); return; }
      submitting = true;
      if (msgEl) msgEl.textContent = core ? core.dataset.working : "";
      try {
        var fd = new FormData(form);
        if (core) {
          frozen = Array.from(form.querySelectorAll("input:enabled, button:enabled, select:enabled, textarea:enabled"));
          frozen.forEach(function (el) { el.disabled = true; });
        }
        if (submitBtn) submitBtn.disabled = true;
        var checkoutToken = null;
        try {
          var resv = await apiJson("/api/public/commerce/checkout/reserve", { method: "POST", body: JSON.stringify({}) });
          checkoutToken = resv && resv.checkout_token;
        } catch (_) {}

        var rateRaw = fd.get("shipping_rate_id");
        var body = {
          idempotency_key: idempKey,
          checkout_token: checkoutToken,
          customer_name: String(fd.get("customer_name") || ""),
          customer_phone: String(fd.get("customer_phone") || ""),
          customer_email: String(fd.get("customer_email") || "") || null,
          shipping_address: {
            recipient_name: String(fd.get("customer_name") || ""),
            phone: String(fd.get("customer_phone") || ""),
            address_line1: String(fd.get("address_line1") || ""),
            ward_or_district: String(fd.get("ward_or_district") || "") || null,
            city_or_province: String(fd.get("city_or_province") || ""),
            country_code: String(fd.get("country_code") || "VN")
          },
          shipping_rate_id: rateRaw ? parseInt(String(rateRaw), 10) : null,
          payment_method: String(fd.get("payment_method") || "cod"),
          customer_note: String(fd.get("customer_note") || "") || null,
          expected_total_minor: computeExpectedTotalMinor(),
          locale: shellCfg.locale || null
        };
        var out = await apiJson("/api/public/commerce/checkout", { method: "POST", body: JSON.stringify(body) });
        setCartActiveHint(0);
        if (out && typeof out.redirect_url === "string") {
          var target = out.redirect_url.trim();
          window.location.assign(safeUrlOr(target, safeUrlOr(shellCfg.order_received_url, "/order-received") + "?order=" + encodeURIComponent(out.order_number || "")));
        }
      } catch (err) {
        submitting = false;
        frozen.forEach(function (el) { el.disabled = false; });
        if (submitBtn) submitBtn.disabled = false;
        if (err && err.status === 409 && err.data && err.data.code === "price_changed") {
          idempKey = genUuid();
          var d = err.data;
          var shipAmt = computeShippingAmt();
          if (d.cart && d.cart.currency) summaryCur = d.cart.currency;
          if (summaryBox) {
            var nextBase = (d.cart && typeof d.cart.total_minor === "number")
              ? d.cart.total_minor
              : (typeof d.updated_total_minor === "number" ? Math.max(0, d.updated_total_minor - shipAmt) : null);
            if (nextBase != null) summaryBox.setAttribute("data-base-total", String(nextBase));
            syncSummaryTotals();
            if (d.updated_total_formatted) {
              var totEl = summaryBox.querySelector("[data-od-summary-total]");
              if (totEl) totEl.textContent = d.updated_total_formatted;
            }
          }
          if (d.cart) window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: d.cart }));
          showQuoteState(false);
          if (msgEl) msgEl.textContent = lbl("price_changed_retry", d.message || err.message);
          if (countrySel && ratesWrap) refreshRates();
          return;
        }
        if (msgEl) msgEl.textContent = err.message;
        showQuoteState(false);
      }
    });
    enableManagedForm(form);
    showQuoteState(false);
  }

  function initOrderLookupPage() {
    var form = document.querySelector("[data-od-lookup-form]");
    if (!form) return;
    var outBox = document.querySelector("[data-od-lookup-result]");
    var orderInput = form.querySelector('[name="order_number"]');
    var phoneInput = form.querySelector('[name="customer_phone"]');
    var tokenInput = form.querySelector('[name="lookup_token"]');
    var orderErr = form.querySelector("[data-od-lookup-order-error]");
    var groupErr = form.querySelector("[data-od-lookup-group-error]");
    var serverErr = form.querySelector("[data-od-lookup-server-error]");

    function clearOrderErr() {
      if (orderErr) {
        orderErr.textContent = "";
        orderErr.hidden = true;
      }
      if (orderInput) {
        orderInput.removeAttribute("aria-invalid");
        orderInput.removeAttribute("aria-describedby");
      }
    }
    function clearGroupErr() {
      if (groupErr) {
        groupErr.textContent = "";
        groupErr.hidden = true;
      }
      [phoneInput, tokenInput].forEach(function (inp) {
        if (!inp) return;
        inp.removeAttribute("aria-invalid");
        inp.removeAttribute("aria-describedby");
      });
    }
    function clearServerErr() {
      if (serverErr) {
        serverErr.textContent = "";
        serverErr.hidden = true;
      }
    }

    var core = form.closest("[data-od-transaction]");
    var latest = 0;
    if (core) form.addEventListener("input", function () {
      latest++;
      if (outBox) clearChildren(outBox);
      var button = form.querySelector('[type="submit"]');
      if (button) button.disabled = false;
    });
    if (orderInput) orderInput.addEventListener("input", function () { clearOrderErr(); clearServerErr(); });
    if (phoneInput) phoneInput.addEventListener("input", function () { clearGroupErr(); clearServerErr(); });
    if (tokenInput) tokenInput.addEventListener("input", function () { clearGroupErr(); clearServerErr(); });

    form.addEventListener("submit", async function (ev) {
      ev.preventDefault();
      var ticket = ++latest;
      var orderNum = String((orderInput && orderInput.value) || "").trim();
      var phone = String((phoneInput && phoneInput.value) || "").trim();
      var token = String((tokenInput && tokenInput.value) || "").trim();

      clearOrderErr();
      clearGroupErr();
      clearServerErr();
      if (outBox) clearChildren(outBox);

      var firstBad = null;
      if (!orderNum) {
        if (orderErr) {
          orderErr.textContent = lbl("lookup_order_required", "Please enter your order number.");
          orderErr.hidden = false;
        }
        if (orderInput) {
          orderInput.setAttribute("aria-invalid", "true");
          if (orderErr && orderErr.id) orderInput.setAttribute("aria-describedby", orderErr.id);
          firstBad = orderInput;
        }
      }
      if (!phone && !token) {
        if (groupErr) {
          groupErr.textContent = lbl("lookup_contact_required", "Please enter your phone number or lookup token.");
          groupErr.hidden = false;
        }
        [phoneInput, tokenInput].forEach(function (inp) {
          if (!inp) return;
          inp.setAttribute("aria-invalid", "true");
          if (groupErr && groupErr.id) inp.setAttribute("aria-describedby", groupErr.id);
        });
        if (!firstBad) firstBad = phoneInput || tokenInput;
      }
      if (firstBad) {
        if (typeof firstBad.focus === "function") firstBad.focus();
        return;
      }

      var submitBtn = form.querySelector('[type="submit"]');
      if (submitBtn) submitBtn.disabled = true;
      try {
        if (core && outBox) outBox.textContent = core.dataset.working;
        var res = await apiJson("/api/public/commerce/orders/lookup", {
          method: "POST",
          body: JSON.stringify({
            order_number: orderNum,
            customer_phone: phone || null,
            lookup_token: token || null,
            locale: shellCfg.locale || "vi"
          })
        });
        if (ticket !== latest) return;
        if (outBox) clearChildren(outBox);
        if (outBox && res) {
          var card = document.createElement("div");
          card.className = "border border-od-border rounded-lg p-5 space-y-3 mt-4 bg-od-surface";
          var h = document.createElement("h2");
          h.className = "font-semibold text-lg";
          h.textContent = res.order_number + " \u2014 " + (res.fulfillment_status_label || res.fulfillment_status) + " / " + (res.payment_status_label || res.payment_status);
          var p1 = document.createElement("p");
          p1.className = "text-sm text-od-muted";
          p1.textContent = res.customer_name + " (" + res.customer_phone + ")";
          var p2 = document.createElement("p");
          p2.className = "font-bold tabular-nums";
          p2.textContent = formatMinor(res.total_minor, res.currency);
          card.appendChild(h);
          card.appendChild(p1);
          card.appendChild(p2);

          if (Array.isArray(res.items) && res.items.length) {
            var ul = document.createElement("ul");
            ul.className = "divide-y divide-od-border text-sm border-t border-od-border pt-2";
            res.items.forEach(function (it) {
              var li = document.createElement("li");
              li.className = "flex justify-between gap-2 py-1.5";
              var left = document.createElement("span");
              left.textContent = it.product_title + " \u00d7 " + it.qty;
              var right = document.createElement("span");
              right.className = "tabular-nums";
              right.textContent = formatMinor(it.line_total_minor, res.currency);
              li.appendChild(left);
              li.appendChild(right);
              ul.appendChild(li);
            });
            card.appendChild(ul);
          }

          if (res.bank_transfer && res.vietqr_svg) {
            var qrWrap = document.createElement("div");
            qrWrap.className = "border border-od-border rounded-lg p-4 bg-od-surface-alt space-y-2";
            var qrSvgBox = document.createElement("div");
            qrSvgBox.className = "max-w-[14rem] mx-auto bg-white p-2 rounded border border-od-border";
            appendSvgSafely(qrSvgBox, res.vietqr_svg);
            var bankInfo = document.createElement("p");
            bankInfo.className = "text-xs text-od-muted text-center";
            bankInfo.textContent = (res.bank_transfer.bank_id || "") + " \u00b7 " + (res.bank_transfer.account_number || "") + " \u00b7 " + (res.bank_transfer.memo || res.order_number);
            qrWrap.appendChild(qrSvgBox);
            qrWrap.appendChild(bankInfo);
            card.appendChild(qrWrap);
          }
          outBox.appendChild(card);
        }
      } catch (err) {
        if (ticket !== latest) return;
        if (outBox) clearChildren(outBox);
        var msg = lbl("lookup_generic_error", "Unable to look up the order right now. Please try again.");
        if (err && err.status === 404) msg = lbl("lookup_not_found", "No order matched the details you entered.");
        else if (err && err.status === 429) msg = lbl("lookup_rate_limited", "Too many lookup attempts. Please try again shortly.");
        if (serverErr) {
          serverErr.textContent = msg;
          serverErr.hidden = false;
        } else if (outBox) {
          outBox.textContent = msg;
        }
      } finally {
        if (ticket === latest && submitBtn) submitBtn.disabled = false;
      }
    });
    enableManagedForm(form);
  }

  async function getCustomerMe() {
    try {
      var r = await fetch("/api/customer/me", { credentials: "same-origin", cache: "no-store" });
      if (r.status === 401) {
        clearCustomerHint();
        return null;
      }
      if (!r.ok) return null;
      var me = await r.json();
      if (me && me.csrf_token) cachedCustomerCsrf = me.csrf_token;
      return me;
    } catch (_) { return null; }
  }

  function initDownloadButtons() {
    var claim = document.querySelector("[data-od-transaction] [data-od-claim-form]");
    if (claim) claim.addEventListener("submit", function (ev) {
      ev.preventDefault();
      var button = claim.querySelector('[type="submit"]');
      if (button) redeem(button, claim.dataset.grant, claim);
    });
    document.addEventListener("click", function (ev) {
      var btn = ev.target.closest("[data-od-download-grant]");
      if (!btn) return;
      ev.preventDefault();
      redeem(btn, btn.getAttribute("data-od-download-grant"), null);
    });

    async function redeem(btn, gid, form) {
      if (btn.disabled || !gid) return;
      var core = form && form.closest("[data-od-transaction]");
      var body = form ? Object.fromEntries(new FormData(form)) : {};
      var msgEl = (btn.closest("section") || document).querySelector("[data-od-download-msg]");
      btn.disabled = true;
      if (core && msgEl) msgEl.textContent = core.dataset.working;
      try {
        var me = await getCustomerMe();
        var hdrs = { "Content-Type": "application/json", "Accept": "application/json" };
        if (me && me.csrf_token) hdrs["x-customer-csrf"] = me.csrf_token;
        var resp = await fetch("/api/public/commerce/downloads/" + encodeURIComponent(gid), {
          method: "POST",
          credentials: "same-origin",
          headers: hdrs,
          body: JSON.stringify(body)
        });
        var ct = (resp.headers.get("content-type") || "").toLowerCase();
        if (!resp.ok) {
          if (core) {
            if (msgEl) msgEl.textContent = resp.status >= 500 ? core.dataset.downloadUncertain : core.dataset.downloadDenied;
            return;
          }
          var errTxt = await resp.text();
          var errMsg = errTxt || ("HTTP " + resp.status);
          try { var parsedErr = JSON.parse(errTxt); if (parsedErr && parsedErr.error) errMsg = parsedErr.error; } catch (_) {}
          throw new Error(errMsg);
        }
        if (ct.indexOf("application/json") !== -1 && !resp.headers.has("content-disposition")) {
          var data = await resp.json();
          if (!data || !isSafeUrl(data.url)) throw new Error();
          window.location.assign(data.url);
        } else {
          var blob = await resp.blob();
          var cd = resp.headers.get("content-disposition") || "";
          var m = /filename="([^"]+)"/.exec(cd);
          var dlUrl = URL.createObjectURL(blob);
          var a = document.createElement("a");
          a.href = dlUrl;
          a.download = m ? m[1] : ("download-" + gid);
          document.body.appendChild(a);
          a.click();
          a.remove();
          setTimeout(function () { URL.revokeObjectURL(dlUrl); }, 2000);
        }
        if (msgEl) msgEl.textContent = (core && core.dataset.downloadStarted) || btn.getAttribute("data-downloaded-text") || "Download started.";
      } catch (err) {
        if (msgEl) msgEl.textContent = core ? core.dataset.downloadUncertain : err.message;
      } finally {
        btn.disabled = false;
      }
    }
  }

  function initAccountPages() {
    var root = document.querySelector("[data-od-account-page]");
    if (!root) return;
    var authShell = root.querySelector("[data-od-auth-shell]");
    if (authShell) {
      var tablist = authShell.querySelector('[role="tablist"]');
      var loginTab = authShell.querySelector('[data-od-auth-tab="login"]');
      var regTab = authShell.querySelector('[data-od-auth-tab="register"]');
      if (tablist && loginTab && regTab) {
        var mobile = window.matchMedia("(max-width: 767px)");
        var setAuthTab = function (which) {
          var next = which === "register" ? "register" : "login";
          authShell.setAttribute("data-od-auth-active", next);
          if (root.hasAttribute("data-od-transaction")) {
            [loginTab, regTab].forEach(function (tab) {
              var selected = tab.dataset.odAuthTab === next;
              tab.tabIndex = selected ? 0 : -1;
              var panel = document.getElementById(tab.getAttribute("aria-controls"));
              if (panel) {
                panel.hidden = mobile.matches && !selected;
                if (mobile.matches) {
                  panel.setAttribute("role", "tabpanel");
                  panel.setAttribute("aria-labelledby", tab.id);
                } else {
                  panel.removeAttribute("role");
                  panel.removeAttribute("aria-labelledby");
                }
              }
            });
          }
          loginTab.setAttribute("aria-selected", next === "login" ? "true" : "false");
          regTab.setAttribute("aria-selected", next === "register" ? "true" : "false");
        };
        authShell.setAttribute("data-od-auth-tabs-ready", "1");
        tablist.hidden = false;
        setAuthTab("login");
        mobile.addEventListener("change", function () { setAuthTab(authShell.dataset.odAuthActive); });
        [loginTab, regTab].forEach(function (tab) {
          tab.addEventListener("click", function () {
            setAuthTab(tab.getAttribute("data-od-auth-tab"));
          });
          tab.addEventListener("keydown", function (ev) {
            if (ev.key === "ArrowLeft" || ev.key === "ArrowRight") {
              ev.preventDefault();
              var nextTab = tab === loginTab ? regTab : loginTab;
              setAuthTab(nextTab.getAttribute("data-od-auth-tab"));
              nextTab.focus();
            }
          });
        });
      }
    }
    root.addEventListener("click", function (ev) {
      var pwToggle = ev.target.closest("[data-od-toggle-pw]");
      if (pwToggle) {
        var targetId = pwToggle.getAttribute("data-od-toggle-pw");
        var inp = (targetId && document.getElementById(targetId)) || (pwToggle.parentElement && pwToggle.parentElement.querySelector("input"));
        if (inp) {
          var nextType = inp.type === "password" ? "text" : "password";
          inp.type = nextType;
          pwToggle.setAttribute("aria-pressed", nextType === "text" ? "true" : "false");
        }
      }
    });
    var loginForm = root.querySelector("[data-od-customer-login]");
    if (loginForm) {
      loginForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        var fd = new FormData(loginForm);
        var msg = loginForm.querySelector("[data-od-login-msg]");
        try {
          var loginRes = await apiJson("/api/customer/login", {
            method: "POST",
            body: JSON.stringify({ email: String(fd.get("email") || ""), password: String(fd.get("password") || "") })
          });
          if (loginRes && loginRes.csrf_token) cachedCustomerCsrf = loginRes.csrf_token;
          if (wishlistCtrl && typeof wishlistCtrl.mergeGuest === "function") {
            try { await wishlistCtrl.mergeGuest(loginRes && loginRes.csrf_token); } catch (_) {}
          }
          window.location.reload();
        } catch (err) { if (msg) msg.textContent = err.message; }
      });
    }
    var regForm = root.querySelector("[data-od-customer-register]");
    if (regForm) {
      regForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        var fd = new FormData(regForm);
        var msg = regForm.querySelector("[data-od-register-msg]");
        try {
          var regRes = await apiJson("/api/customer/register", {
            method: "POST",
            body: JSON.stringify({ display_name: String(fd.get("display_name") || ""), email: String(fd.get("email") || ""), password: String(fd.get("password") || "") })
          });
          if (regRes && regRes.csrf_token) cachedCustomerCsrf = regRes.csrf_token;
          if (wishlistCtrl && typeof wishlistCtrl.mergeGuest === "function") {
            try { await wishlistCtrl.mergeGuest(regRes && regRes.csrf_token); } catch (_) {}
          }
          window.location.reload();
        } catch (err) { if (msg) msg.textContent = err.message; }
      });
    }
    var logoutBtn = root.querySelector("[data-od-customer-logout]");
    if (logoutBtn) {
      logoutBtn.addEventListener("click", async function () {
        var me = await getCustomerMe();
        if (!me || !me.csrf_token) return;
        await fetch("/api/customer/logout", { method: "POST", credentials: "same-origin", headers: { "x-customer-csrf": me.csrf_token } });
        clearCustomerHint();
        window.location.reload();
      });
    }
    var profForm = root.querySelector("[data-od-profile-form]");
    if (profForm) {
      profForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        var msg = profForm.querySelector("[data-od-profile-msg]");
        try {
          var me = await getCustomerMe();
          if (!me || !me.csrf_token) throw new Error("Not signed in");
          var fd = new FormData(profForm);
          await apiJson("/api/customer/me", {
            method: "PATCH",
            headers: { "Content-Type": "application/json", "x-customer-csrf": me.csrf_token },
            body: JSON.stringify({ display_name: String(fd.get("display_name") || "") })
          });
          if (msg) msg.textContent = profForm.getAttribute("data-saved-text") || "Profile saved.";
        } catch (err) { if (msg) msg.textContent = err.message; }
      });
    }
    var core = root.hasAttribute("data-od-transaction");
    var addressBusy = false;
    if (core && history.state && history.state.odAddressesSaved) {
      history.replaceState(Object.assign({}, history.state, {odAddressesSaved: false}), "");
      var notice = root.querySelector("[data-od-addr-msg]");
      if (notice) { notice.textContent = root.dataset.addressesUpdated; notice.focus(); }
    }
    async function mutateAddresses(transformFn) {
      if (addressBusy) return;
      addressBusy = true;
      try {
        await saveAddresses(transformFn);
      } finally {
        addressBusy = false;
      }
    }
    async function saveAddresses(transformFn) {
      var me = await getCustomerMe();
      if (!me || !me.csrf_token) throw new Error("Not signed in");
      var cur = await apiJson("/api/public/commerce/account/addresses", { method: "GET" });
      var nextList = transformFn(Array.isArray(cur && cur.addresses) ? cur.addresses : []);
      await apiJson("/api/public/commerce/account/addresses", {
        method: "PUT",
        headers: { "Content-Type": "application/json", "x-customer-csrf": me.csrf_token },
        body: JSON.stringify({ addresses: nextList })
      });
      if (core) history.replaceState(Object.assign({}, history.state, {odAddressesSaved: true}), "");
      window.location.reload();
    }
    var addrForm = root.querySelector("[data-od-address-form]");
    if (addrForm) {
      addrForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        var msg = addrForm.querySelector("[data-od-addr-msg]");
        try {
          var fd = new FormData(addrForm);
          var isDef = Boolean(fd.get("is_default"));
          await mutateAddresses(function (list) {
            var base = list.map(function (a) { return { id: a.id, label: a.label, is_default: isDef ? false : Boolean(a.is_default), address: a.address }; });
            base.push({
              label: String(fd.get("label") || "") || null,
              is_default: isDef,
              address: {
                recipient_name: String(fd.get("recipient_name") || ""),
                phone: String(fd.get("phone") || ""),
                address_line1: String(fd.get("address_line1") || ""),
                ward_or_district: String(fd.get("ward_or_district") || "") || null,
                city_or_province: String(fd.get("city_or_province") || ""),
                country_code: String(fd.get("country_code") || "VN")
              }
            });
            return base;
          });
        } catch (err) { if (msg) msg.textContent = err.message; }
      });
    }
    root.addEventListener("click", async function (ev) {
      var delBtn = ev.target.closest("[data-od-addr-delete]");
      var defBtn = ev.target.closest("[data-od-addr-default]");
      if (!delBtn && !defBtn) return;
      var msg = root.querySelector("[data-od-addr-msg]");
      try {
        if (delBtn) {
          var delId = delBtn.getAttribute("data-od-addr-delete");
          await mutateAddresses(function (list) { return list.filter(function (a) { return a.id !== delId; }); });
        } else if (defBtn) {
          var defId = defBtn.getAttribute("data-od-addr-default");
          await mutateAddresses(function (list) { return list.map(function (a) { return { id: a.id, label: a.label, is_default: a.id === defId, address: a.address }; }); });
        }
      } catch (err) { if (msg) msg.textContent = err.message; }
    });
    root.querySelectorAll("[data-od-managed-form]").forEach(enableManagedForm);
  }

  var compareSyncFn = function () {};

  function initWishlist() {
    var mode = "guest";
    var serverItems = [];
    var statusMsg = "";

    function readGuest() {
      var raw = readStorageJson(WISHLIST_STORAGE_KEY, []);
      if (!Array.isArray(raw)) return [];
      var out = [];
      var seen = Object.create(null);
      for (var i = 0; i < raw.length && out.length < MAX_WISHLIST_ITEMS; i++) {
        var row = raw[i];
        var eid = row && parsePositiveInt(row.entry_id);
        if (!eid) continue;
        var vid = row.variant_id != null ? parsePositiveInt(row.variant_id) : null;
        var key = eid + ":" + (vid || 0);
        if (seen[key]) continue;
        seen[key] = true;
        out.push({ entry_id: eid, variant_id: vid });
      }
      return out;
    }

    function writeGuest(items) {
      writeStorageJson(WISHLIST_STORAGE_KEY, items.slice(0, MAX_WISHLIST_ITEMS));
    }

    function activeItems() {
      return mode === "server" ? serverItems : readGuest();
    }

    function isSaved(eid, vid) {
      var items = activeItems();
      return items.some(function (it) {
        if (it.entry_id !== eid) return false;
        return vid != null ? it.variant_id === vid : true;
      });
    }

    async function ensureCsrf(explicitCsrf) {
      if (explicitCsrf) {
        cachedCustomerCsrf = explicitCsrf;
        return explicitCsrf;
      }
      if (cachedCustomerCsrf) return cachedCustomerCsrf;
      var me = await getCustomerMe();
      return me && me.csrf_token ? me.csrf_token : null;
    }

    function buildWishlistCardNode(it, prod, inDrawer) {
      var row = document.createElement(inDrawer ? "li" : "article");
      row.className = inDrawer
        ? "flex items-center gap-3 py-3 border-b border-od-border last:border-b-0"
        : "flex flex-col justify-between gap-3 rounded-lg border border-od-border p-4 bg-od-surface";
      var top = document.createElement("div");
      top.className = "flex items-center gap-3 min-w-0";
      if (prod && prod.thumbnail_url && isSafeUrl(prod.thumbnail_url)) {
        var img = document.createElement("img");
        img.src = prod.thumbnail_url;
        img.alt = prod.title || "";
        img.className = "w-14 h-14 object-cover rounded shrink-0 bg-od-surface-alt";
        top.appendChild(img);
      }
      var meta = document.createElement("div");
      meta.className = "min-w-0 flex-1 space-y-1";
      var titleEl = prod && isSafeUrl(prod.url) ? document.createElement("a") : document.createElement("span");
      if (titleEl.tagName === "A") titleEl.href = prod.url;
      titleEl.className = "font-medium text-sm hover:underline block truncate";
      titleEl.textContent = (prod && prod.title) || ("#" + it.entry_id);
      meta.appendChild(titleEl);
      if (it.variant_title) {
        var vSpan = document.createElement("div");
        vSpan.className = "text-xs text-od-muted";
        vSpan.textContent = it.variant_title;
        meta.appendChild(vSpan);
      }
      if (prod && prod.price_formatted) {
        var priceEl = document.createElement("div");
        priceEl.className = "text-sm font-semibold tabular-nums";
        priceEl.textContent = prod.price_formatted;
        meta.appendChild(priceEl);
      }
      top.appendChild(meta);
      row.appendChild(top);

      var rm = document.createElement("button");
      rm.type = "button";
      rm.className = "od-wishlist-remove px-2.5 py-1.5 text-xs rounded border border-od-border hover:bg-od-surface-alt shrink-0";
      rm.setAttribute("data-od-wishlist-remove", String(it.entry_id));
      if (it.variant_id != null) rm.setAttribute("data-variant-id", String(it.variant_id));
      rm.textContent = lbl("wishlist_remove", "Remove from wishlist");
      row.appendChild(rm);
      return row;
    }

    async function hydrateGuestDrawer(dlg, guestList) {
      var listEl = dlg.querySelector("[data-od-wishlist-items]");
      var emptyEl = dlg.querySelector("[data-od-wishlist-empty]");
      var msgEl = dlg.querySelector("[data-od-wishlist-msg]");
      if (msgEl) msgEl.textContent = statusMsg || "";
      if (!listEl) return;
      clearChildren(listEl);
      if (!guestList.length) {
        if (emptyEl) emptyEl.hidden = false;
        return;
      }
      if (emptyEl) emptyEl.hidden = true;
      var byId = Object.create(null);
      var ids = [];
      guestList.forEach(function (it) {
        if (ids.indexOf(it.entry_id) === -1 && ids.length < 24) ids.push(it.entry_id);
      });
      if (ids.length) {
        try {
          var res = await apiJson("/api/public/commerce/products/batch?ids=" + encodeURIComponent(ids.join(",")) + "&locale=" + encodeURIComponent(currentLocale()), { method: "GET" });
          (res && res.items || []).forEach(function (p) { byId[p.entry_id] = p; });
        } catch (_) {}
      }
      if (!dlg.open && !dlg.hasAttribute("open")) return;
      clearChildren(listEl);
      guestList.forEach(function (it) {
        listEl.appendChild(buildWishlistCardNode(it, byId[it.entry_id] || null, true));
      });
    }

    function renderAccountSection() {
      var sec = document.querySelector("[data-od-account-wishlist]");
      if (!sec) return;
      var listEl = sec.querySelector("[data-od-wishlist-list]");
      var emptyEl = sec.querySelector("[data-od-wishlist-empty]");
      var msgEl = sec.querySelector("[data-od-wishlist-msg]");
      if (msgEl) msgEl.textContent = statusMsg || "";
      if (!listEl) return;
      clearChildren(listEl);
      var items = activeItems();
      if (emptyEl) emptyEl.hidden = items.length > 0;
      items.forEach(function (it) {
        listEl.appendChild(buildWishlistCardNode(it, it.product || null, false));
      });
    }

    function renderDrawerIfOpen() {
      var dlg = document.querySelector("dialog[data-od-wishlist-drawer]");
      if (!dlg || (!dlg.open && !dlg.hasAttribute("open"))) return;
      var listEl = dlg.querySelector("[data-od-wishlist-items]");
      var emptyEl = dlg.querySelector("[data-od-wishlist-empty]");
      var msgEl = dlg.querySelector("[data-od-wishlist-msg]");
      if (msgEl) msgEl.textContent = statusMsg || "";
      if (mode === "server") {
        if (listEl) clearChildren(listEl);
        if (emptyEl) emptyEl.hidden = serverItems.length > 0;
        if (listEl) serverItems.forEach(function (it) {
          listEl.appendChild(buildWishlistCardNode(it, it.product || null, true));
        });
      } else {
        hydrateGuestDrawer(dlg, readGuest());
      }
    }

    function syncUi() {
      var items = activeItems();
      document.querySelectorAll("[data-od-wishlist-badge-count]").forEach(function (el) {
        el.textContent = String(items.length);
      });
      document.querySelectorAll("[data-od-wishlist-toggle]").forEach(function (btn) {
        var eid = parsePositiveInt(btn.getAttribute("data-entry-id"));
        if (!eid) return;
        var vid = parsePositiveInt(btn.getAttribute("data-variant-id"));
        var saved = isSaved(eid, vid);
        btn.setAttribute("aria-pressed", saved ? "true" : "false");
        btn.classList.toggle("is-active", saved);
        btn.setAttribute("aria-label", saved ? lbl("wishlist_remove", "Remove from wishlist") : lbl("wishlist_add", "Add to wishlist"));
      });
      renderAccountSection();
      renderDrawerIfOpen();
    }

    function ensureWishlistDrawer(triggerHref) {
      var dlg = document.querySelector("dialog[data-od-wishlist-drawer]");
      if (dlg) {
        var acctLink = dlg.querySelector("[data-od-wishlist-account-link]");
        if (acctLink && triggerHref) acctLink.href = safeUrlOr(triggerHref, safeUrlOr(shellCfg.account_url, "/account") + "#wishlist");
        return dlg;
      }
      dlg = document.createElement("dialog");
      dlg.className = "od-wishlist-drawer";
      dlg.setAttribute("data-od-wishlist-drawer", "1");
      dlg.setAttribute("aria-label", lbl("wishlist_drawer_title", "Wishlist"));

      var hdr = document.createElement("div");
      hdr.className = "od-drawer-header";
      var ttl = document.createElement("h2");
      ttl.className = "text-base font-semibold m-0";
      ttl.textContent = lbl("wishlist_drawer_title", "Wishlist");
      var closeBtn = document.createElement("button");
      closeBtn.type = "button";
      closeBtn.className = "px-2.5 py-1.5 rounded border border-od-border text-sm";
      closeBtn.setAttribute("data-od-dialog-close", "1");
      closeBtn.setAttribute("aria-label", lbl("close", "Close"));
      closeBtn.textContent = "\u00d7";
      hdr.appendChild(ttl);
      hdr.appendChild(closeBtn);

      var body = document.createElement("div");
      body.className = "od-drawer-body space-y-3";
      var msg = document.createElement("p");
      msg.className = "text-xs text-rose-600";
      msg.setAttribute("role", "status");
      msg.setAttribute("data-od-wishlist-msg", "1");
      var ul = document.createElement("ul");
      ul.className = "divide-y divide-od-border";
      ul.setAttribute("data-od-wishlist-items", "1");
      var empty = document.createElement("p");
      empty.className = "text-sm text-od-muted py-6 text-center";
      empty.setAttribute("data-od-wishlist-empty", "1");
      empty.textContent = lbl("wishlist_empty", "No saved wishlist items yet.");
      body.appendChild(msg);
      body.appendChild(ul);
      body.appendChild(empty);

      var ftr = document.createElement("div");
      ftr.className = "od-drawer-footer";
      var link = document.createElement("a");
      link.setAttribute("data-od-wishlist-account-link", "1");
      link.className = "block w-full text-center px-4 py-2 rounded bg-od-primary text-od-primary-text text-sm font-medium no-underline";
      link.href = safeUrlOr(triggerHref, safeUrlOr(shellCfg.account_url, "/account") + "#wishlist");
      link.textContent = lbl("wishlist_view_account", "Manage in account");
      ftr.appendChild(link);

      dlg.appendChild(hdr);
      dlg.appendChild(body);
      dlg.appendChild(ftr);
      document.body.appendChild(dlg);
      wireDialogDismiss(dlg);
      return dlg;
    }

    async function fetchServerWishlist() {
      try {
        var res = await apiJson("/api/public/commerce/account/wishlist?locale=" + encodeURIComponent(currentLocale()), { method: "GET" });
        mode = "server";
        serverItems = Array.isArray(res && res.items) ? res.items : [];
        statusMsg = "";
      } catch (err) {
        if (err && err.status === 401) {
          clearCustomerHint();
          mode = "guest";
          serverItems = [];
        }
      }
      syncUi();
    }

    async function mergeGuest(explicitCsrf) {
      var guest = readGuest();
      if (!guest.length) {
        if (hasCustomerHint()) await fetchServerWishlist();
        return null;
      }
      var csrf = await ensureCsrf(explicitCsrf);
      if (!csrf) return null;
      var res = await apiJson("/api/public/commerce/account/wishlist/merge?locale=" + encodeURIComponent(currentLocale()), {
        method: "POST",
        headers: { "x-customer-csrf": csrf },
        body: JSON.stringify({ items: guest })
      });
      removeStorageKey(WISHLIST_STORAGE_KEY);
      mode = "server";
      serverItems = Array.isArray(res && res.items) ? res.items : [];
      statusMsg = "";
      syncUi();
      return res;
    }

    function toggleGuest(eid, vid, forceRemove) {
      var list = readGuest();
      var exists = isSaved(eid, vid);
      statusMsg = "";
      if (exists || forceRemove) {
        var next = list.filter(function (it) {
          if (it.entry_id !== eid) return true;
          return vid != null ? it.variant_id !== vid : false;
        });
        writeGuest(next);
        syncUi();
        return;
      }
      if (list.length >= MAX_WISHLIST_ITEMS) {
        statusMsg = lbl("wishlist_limit_reached", "Wishlist limit of 100 items reached.");
        syncUi();
        return;
      }
      list.unshift({ entry_id: eid, variant_id: vid });
      writeGuest(list);
      syncUi();
    }

    async function toggleWishlist(eid, vid, forceRemove) {
      statusMsg = "";
      if (mode !== "server") {
        toggleGuest(eid, vid, forceRemove);
        return;
      }
      var removeAction = forceRemove || isSaved(eid, vid);
      try {
        var csrf = await ensureCsrf(null);
        if (!csrf) {
          clearCustomerHint();
          mode = "guest";
          toggleGuest(eid, vid, forceRemove);
          return;
        }
        var loc = encodeURIComponent(currentLocale());
        var out;
        if (removeAction) {
          var q = "?locale=" + loc + (vid != null ? "&variant_id=" + encodeURIComponent(String(vid)) : "");
          out = await apiJson("/api/public/commerce/account/wishlist/" + eid + q, {
            method: "DELETE",
            headers: { "x-customer-csrf": csrf }
          });
        } else {
          out = await apiJson("/api/public/commerce/account/wishlist?locale=" + loc, {
            method: "POST",
            headers: { "x-customer-csrf": csrf },
            body: JSON.stringify({ entry_id: eid, variant_id: vid })
          });
        }
        serverItems = Array.isArray(out && out.items) ? out.items : serverItems;
      } catch (err) {
        if (err && err.status === 401) {
          clearCustomerHint();
          mode = "guest";
          toggleGuest(eid, vid, forceRemove);
          return;
        }
        if (err && err.status === 422) {
          statusMsg = lbl("wishlist_limit_reached", (err.data && err.data.message) || err.message);
        } else if (err && err.message) {
          statusMsg = err.message;
        }
      }
      syncUi();
    }

    document.addEventListener("click", function (ev) {
      var toggleBtn = ev.target.closest("[data-od-wishlist-toggle]");
      if (toggleBtn) {
        ev.preventDefault();
        var eid = parsePositiveInt(toggleBtn.getAttribute("data-entry-id"));
        if (!eid) return;
        var vid = parsePositiveInt(toggleBtn.getAttribute("data-variant-id"));
        toggleWishlist(eid, vid, false);
        return;
      }
      var rmBtn = ev.target.closest("[data-od-wishlist-remove]");
      if (rmBtn) {
        ev.preventDefault();
        var rEid = parsePositiveInt(rmBtn.getAttribute("data-od-wishlist-remove"));
        if (!rEid) return;
        var rVid = parsePositiveInt(rmBtn.getAttribute("data-variant-id"));
        toggleWishlist(rEid, rVid, true);
        return;
      }
      var drawerTrigger = ev.target.closest('[data-od-wishlist-trigger="drawer"]');
      if (drawerTrigger) {
        ev.preventDefault();
        var dlg = ensureWishlistDrawer(drawerTrigger.getAttribute("data-href"));
        openModalDialog(dlg, drawerTrigger);
        renderDrawerIfOpen();
      }
    });

    wishlistCtrl = { syncUi: syncUi, mergeGuest: mergeGuest };

    if (hasCustomerHint()) {
      if (readGuest().length) {
        mergeGuest(null).catch(function (err) {
          if (err && err.status === 401) {
            clearCustomerHint();
            mode = "guest";
          }
          syncUi();
        });
      } else {
        fetchServerWishlist();
      }
    } else {
      syncUi();
    }
  }

  function initCompare() {
    var statusMsg = "";

    function readIds() {
      var raw = readStorageJson(COMPARE_STORAGE_KEY, []);
      if (!Array.isArray(raw)) return [];
      var out = [];
      for (var i = 0; i < raw.length && out.length < MAX_COMPARE_ITEMS; i++) {
        var id = parsePositiveInt(raw[i]);
        if (id && out.indexOf(id) === -1) out.push(id);
      }
      return out;
    }

    function writeIds(ids) {
      writeStorageJson(COMPARE_STORAGE_KEY, ids.slice(0, MAX_COMPARE_ITEMS));
    }

    function ensureTray(createIfMissing) {
      var tray = document.querySelector("[data-od-compare-tray]");
      if (tray || !createIfMissing) return tray;
      tray = document.createElement("aside");
      tray.className = "od-compare-tray";
      tray.setAttribute("data-od-compare-tray", "1");
      tray.setAttribute("role", "region");
      tray.setAttribute("aria-label", lbl("compare_title", "Compare products"));

      var row = document.createElement("div");
      row.className = "od-compare-tray-actions";
      var openBtn = document.createElement("button");
      openBtn.type = "button";
      openBtn.className = "od-compare-open-btn";
      openBtn.setAttribute("data-od-compare-open", "1");
      var clearBtn = document.createElement("button");
      clearBtn.type = "button";
      clearBtn.className = "od-compare-clear-btn";
      clearBtn.setAttribute("data-od-compare-clear", "1");
      clearBtn.textContent = lbl("compare_clear", "Clear all");
      row.appendChild(openBtn);
      row.appendChild(clearBtn);

      var statusEl = document.createElement("p");
      statusEl.className = "text-xs text-rose-600 m-0";
      statusEl.setAttribute("role", "status");
      statusEl.setAttribute("data-od-compare-status", "1");

      tray.appendChild(row);
      tray.appendChild(statusEl);
      document.body.appendChild(tray);
      return tray;
    }

    function syncUi() {
      var ids = readIds();
      document.querySelectorAll("[data-od-compare-toggle]").forEach(function (btn) {
        var eid = parsePositiveInt(btn.getAttribute("data-entry-id"));
        if (!eid) return;
        var active = ids.indexOf(eid) !== -1;
        btn.setAttribute("aria-pressed", active ? "true" : "false");
        btn.classList.toggle("is-active", active);
        btn.setAttribute("aria-label", active ? lbl("compare_remove", "Remove from compare") : lbl("compare_add", "Add to compare"));
      });
      var showTray = ids.length > 0 || Boolean(statusMsg);
      var tray = ensureTray(showTray);
      if (!tray) return;
      tray.hidden = !showTray;
      var openBtn = tray.querySelector("[data-od-compare-open]");
      var clearBtn = tray.querySelector("[data-od-compare-clear]");
      var statusEl = tray.querySelector("[data-od-compare-status]");
      if (openBtn) {
        openBtn.textContent = lbl("compare_open", "Compare ({count})").replace("{count}", String(ids.length));
        openBtn.disabled = ids.length === 0;
      }
      if (clearBtn) clearBtn.hidden = ids.length === 0;
      if (statusEl) {
        statusEl.textContent = statusMsg || "";
        statusEl.hidden = !statusMsg;
      }
    }

    function ensureCompareDialog() {
      var dlg = document.querySelector("dialog[data-od-compare-dialog]");
      if (dlg) return dlg;
      dlg = document.createElement("dialog");
      dlg.className = "od-compare-dialog";
      dlg.setAttribute("data-od-compare-dialog", "1");
      dlg.setAttribute("aria-label", lbl("compare_title", "Compare products"));

      var hdr = document.createElement("div");
      hdr.className = "od-drawer-header";
      var ttl = document.createElement("h2");
      ttl.className = "text-base font-semibold m-0";
      ttl.textContent = lbl("compare_title", "Compare products");
      var closeBtn = document.createElement("button");
      closeBtn.type = "button";
      closeBtn.className = "px-2.5 py-1.5 rounded border border-od-border text-sm";
      closeBtn.setAttribute("data-od-dialog-close", "1");
      closeBtn.setAttribute("aria-label", lbl("close", "Close"));
      closeBtn.textContent = "\u00d7";
      hdr.appendChild(ttl);
      hdr.appendChild(closeBtn);

      var body = document.createElement("div");
      body.className = "od-drawer-body";
      body.setAttribute("data-od-compare-body", "1");

      dlg.appendChild(hdr);
      dlg.appendChild(body);
      document.body.appendChild(dlg);
      wireDialogDismiss(dlg);
      return dlg;
    }

    function renderCompareTable(body, items) {
      clearChildren(body);
      if (!items.length) {
        var empty = document.createElement("p");
        empty.className = "text-sm text-od-muted py-6 text-center";
        empty.textContent = lbl("compare_empty", "No products selected to compare.");
        body.appendChild(empty);
        return;
      }
      var wrap = document.createElement("div");
      wrap.className = "overflow-x-auto";
      var table = document.createElement("table");
      table.className = "od-compare-table w-full text-sm border-collapse";

      var thead = document.createElement("thead");
      var hRow = document.createElement("tr");
      var corner = document.createElement("th");
      corner.className = "text-left p-2 border-b border-od-border align-top";
      hRow.appendChild(corner);

      items.forEach(function (item) {
        var th = document.createElement("th");
        th.className = "text-left p-2 border-b border-od-border align-top min-w-[10rem]";
        if (item.thumbnail_url && isSafeUrl(item.thumbnail_url)) {
          var img = document.createElement("img");
          img.src = item.thumbnail_url;
          img.alt = item.title || "";
          img.className = "w-20 h-20 object-cover rounded mb-2 bg-od-surface-alt";
          th.appendChild(img);
        }
        var link = isSafeUrl(item.url) ? document.createElement("a") : document.createElement("span");
        if (link.tagName === "A") link.href = item.url;
        link.className = "font-semibold hover:underline block mb-1";
        link.textContent = item.title || "";
        th.appendChild(link);
        var rm = document.createElement("button");
        rm.type = "button";
        rm.className = "od-compare-remove text-xs underline text-od-muted";
        rm.setAttribute("data-od-compare-remove", String(item.entry_id));
        rm.textContent = lbl("compare_remove", "Remove from compare");
        th.appendChild(rm);
        hRow.appendChild(th);
      });
      thead.appendChild(hRow);
      table.appendChild(thead);

      var tbody = document.createElement("tbody");
      function addRow(labelText, cellFn) {
        var tr = document.createElement("tr");
        var th = document.createElement("th");
        th.className = "text-left font-medium p-2 border-b border-od-border text-xs text-od-muted align-top";
        th.textContent = labelText;
        tr.appendChild(th);
        items.forEach(function (item) {
          var td = document.createElement("td");
          td.className = "p-2 border-b border-od-border align-top";
          cellFn(td, item);
          tr.appendChild(td);
        });
        tbody.appendChild(tr);
      }

      addRow(lbl("price", "Price"), function (td, item) {
        var sp = document.createElement("span");
        sp.className = "font-semibold tabular-nums";
        sp.textContent = item.price_formatted || "-";
        td.appendChild(sp);
        if (item.compare_at_formatted) {
          var del = document.createElement("del");
          del.className = "text-xs opacity-60 ml-1";
          del.textContent = item.compare_at_formatted;
          td.appendChild(del);
        }
      });
      addRow(lbl("stock", "Availability"), function (td, item) {
        td.textContent = item.in_stock ? lbl("in_stock", "In stock") : lbl("out_of_stock", "Out of stock");
      });
      addRow(lbl("rating", "Rating"), function (td, item) {
        td.textContent = (item.review_count > 0 && item.rating_avg != null)
          ? (Number(item.rating_avg).toFixed(1) + " (" + item.review_count + ")")
          : "-";
      });
      addRow(lbl("sku", "SKU"), function (td, item) {
        td.textContent = item.default_sku || "-";
      });
      addRow(lbl("categories", "Categories"), function (td, item) {
        var cats = Array.isArray(item.categories) ? item.categories.map(function (c) { return c.name; }).filter(Boolean) : [];
        td.textContent = cats.length ? cats.join(", ") : "-";
      });

      var attrOrder = [];
      var attrLabels = Object.create(null);
      items.forEach(function (item) {
        (Array.isArray(item.attributes) ? item.attributes : []).forEach(function (a) {
          if (!a || !a.code) return;
          if (!attrLabels[a.code]) {
            attrLabels[a.code] = a.unit ? (a.name + " (" + a.unit + ")") : a.name;
            attrOrder.push(a.code);
          }
        });
      });
      attrOrder.forEach(function (code) {
        addRow(attrLabels[code] || code, function (td, item) {
          var match = (Array.isArray(item.attributes) ? item.attributes : []).find(function (a) { return a.code === code; });
          var vals = match && Array.isArray(match.values) ? match.values.filter(Boolean) : [];
          td.textContent = vals.length ? vals.join(", ") : "-";
        });
      });

      table.appendChild(tbody);
      wrap.appendChild(table);
      body.appendChild(wrap);
    }

    async function loadCompareModal(dlg) {
      var body = dlg.querySelector("[data-od-compare-body]");
      if (!body) return;
      var ids = readIds();
      if (!ids.length) {
        renderCompareTable(body, []);
        return;
      }
      clearChildren(body);
      var loading = document.createElement("p");
      loading.className = "text-sm text-od-muted py-6 text-center";
      loading.textContent = lbl("working", "Working...");
      body.appendChild(loading);
      try {
        var res = await apiJson("/api/public/commerce/products/batch?ids=" + encodeURIComponent(ids.join(",")) + "&locale=" + encodeURIComponent(currentLocale()), { method: "GET" });
        var items = Array.isArray(res && res.items) ? res.items : [];
        var validIds = items.map(function (p) { return p.entry_id; });
        if (validIds.length !== ids.length) {
          writeIds(validIds);
          syncUi();
        }
        renderCompareTable(body, items);
      } catch (err) {
        clearChildren(body);
        var p = document.createElement("p");
        p.className = "text-sm text-rose-600 py-4";
        p.textContent = err.message;
        body.appendChild(p);
      }
    }

    compareSyncFn = syncUi;

    document.addEventListener("click", function (ev) {
      var toggle = ev.target.closest("[data-od-compare-toggle]");
      if (toggle) {
        ev.preventDefault();
        var eid = parsePositiveInt(toggle.getAttribute("data-entry-id"));
        if (!eid) return;
        var ids = readIds();
        var idx = ids.indexOf(eid);
        if (idx !== -1) {
          ids.splice(idx, 1);
          statusMsg = "";
          writeIds(ids);
        } else if (ids.length >= MAX_COMPARE_ITEMS) {
          statusMsg = lbl("compare_limit_reached", "You can compare up to 4 products at a time.");
        } else {
          ids.push(eid);
          statusMsg = "";
          writeIds(ids);
        }
        syncUi();
        return;
      }
      if (ev.target.closest("[data-od-compare-clear]")) {
        ev.preventDefault();
        statusMsg = "";
        removeStorageKey(COMPARE_STORAGE_KEY);
        syncUi();
        var openDlg = document.querySelector("dialog[data-od-compare-dialog]");
        if (openDlg && (openDlg.open || openDlg.hasAttribute("open"))) closeModalDialog(openDlg);
        return;
      }
      var rmBtn = ev.target.closest("[data-od-compare-remove]");
      if (rmBtn) {
        ev.preventDefault();
        var rmId = parsePositiveInt(rmBtn.getAttribute("data-od-compare-remove"));
        if (!rmId) return;
        statusMsg = "";
        writeIds(readIds().filter(function (x) { return x !== rmId; }));
        syncUi();
        var cmpDlg = document.querySelector("dialog[data-od-compare-dialog]");
        if (cmpDlg && (cmpDlg.open || cmpDlg.hasAttribute("open"))) loadCompareModal(cmpDlg);
        return;
      }
      var openTrigger = ev.target.closest("[data-od-compare-open]");
      if (openTrigger) {
        ev.preventDefault();
        var dlg = ensureCompareDialog();
        openModalDialog(dlg, openTrigger);
        loadCompareModal(dlg);
      }
    });

    compareCtrl = { syncUi: syncUi };
    syncUi();
  }

  function initQuickView() {
    var qvSeq = 0;

    function ensureQuickViewDialog() {
      var dlg = document.querySelector("dialog[data-od-quick-view-dialog]");
      if (dlg) return dlg;
      dlg = document.createElement("dialog");
      dlg.className = "od-quick-view-dialog";
      dlg.setAttribute("data-od-quick-view-dialog", "1");
      dlg.setAttribute("aria-label", lbl("quick_view", "Quick view"));

      var hdr = document.createElement("div");
      hdr.className = "od-drawer-header";
      var ttl = document.createElement("h2");
      ttl.className = "text-base font-semibold m-0";
      ttl.textContent = lbl("quick_view", "Quick view");
      var closeBtn = document.createElement("button");
      closeBtn.type = "button";
      closeBtn.className = "px-2.5 py-1.5 rounded border border-od-border text-sm";
      closeBtn.setAttribute("data-od-dialog-close", "1");
      closeBtn.setAttribute("aria-label", lbl("close", "Close"));
      closeBtn.textContent = "\u00d7";
      hdr.appendChild(ttl);
      hdr.appendChild(closeBtn);

      var body = document.createElement("div");
      body.className = "od-drawer-body";
      body.setAttribute("data-od-quick-view-body", "1");

      dlg.appendChild(hdr);
      dlg.appendChild(body);
      document.body.appendChild(dlg);
      wireDialogDismiss(dlg);
      return dlg;
    }

    function renderQuickViewContent(body, product) {
      clearChildren(body);
      var grid = document.createElement("div");
      grid.className = "grid grid-cols-1 gap-6 md:grid-cols-2";

      var imgWrap = document.createElement("div");
      imgWrap.className = "aspect-square rounded overflow-hidden bg-od-surface-alt flex items-center justify-center";
      var qvImg = document.createElement("img");
      qvImg.className = "w-full h-full object-cover";
      qvImg.setAttribute("data-od-qv-img", "1");
      qvImg.alt = product.title || "";
      var firstVarImg = product.variants && product.variants[0] && product.variants[0].image_url;
      var rawSrc = isSafeUrl(product.thumbnail_url) ? product.thumbnail_url : (isSafeUrl(firstVarImg) ? firstVarImg : "");
      if (rawSrc) qvImg.src = rawSrc;
      imgWrap.appendChild(qvImg);
      grid.appendChild(imgWrap);

      var buyBox = document.createElement("div");
      buyBox.className = "od-buy-box space-y-3";
      buyBox.setAttribute("data-od-buy-box", "1");
      buyBox.setAttribute("data-entry-id", String(product.entry_id));

      var heading = document.createElement("h3");
      heading.className = "text-xl font-bold m-0";
      var tLink = isSafeUrl(product.url) ? document.createElement("a") : document.createElement("span");
      if (tLink.tagName === "A") tLink.href = product.url;
      tLink.className = "hover:underline no-underline";
      tLink.textContent = product.title || "";
      heading.appendChild(tLink);
      buyBox.appendChild(heading);

      if (product.sales_count > 0) {
        var sold = document.createElement("span");
        sold.className = "od-sold-count text-xs text-od-muted tabular-nums";
        sold.setAttribute("data-od-sold-count", String(product.sales_count));
        sold.textContent = lbl("sold_count_fmt", "Sold {count}").replace("{count}", String(product.sales_count));
        buyBox.appendChild(sold);
      }

      var fsStrip = document.createElement("div");
      fsStrip.className = "od-flash-sale-strip";
      fsStrip.setAttribute("data-od-flash-sale-strip", "1");
      fsStrip.hidden = true;
      var fsBadge = document.createElement("span");
      fsBadge.className = "od-status-badge od-badge-flash";
      fsBadge.setAttribute("data-od-flash-sale-name", "1");
      var fsTimer = document.createElement("time");
      fsTimer.className = "od-flash-countdown text-xs font-medium tabular-nums";
      fsTimer.setAttribute("data-od-countdown-end", "");
      var fsQuota = document.createElement("span");
      fsQuota.className = "text-xs text-od-muted tabular-nums";
      fsQuota.setAttribute("data-od-flash-sale-quota", "1");
      fsStrip.appendChild(fsBadge);
      fsStrip.appendChild(fsTimer);
      fsStrip.appendChild(fsQuota);
      buyBox.appendChild(fsStrip);

      var priceRow = document.createElement("div");
      priceRow.className = "flex flex-wrap items-baseline gap-2";
      var pSpan = document.createElement("span");
      pSpan.className = "text-2xl font-bold tabular-nums";
      pSpan.setAttribute("data-od-price", "1");
      var cDel = document.createElement("del");
      cDel.className = "text-sm opacity-60";
      cDel.setAttribute("data-od-compare-at", "1");
      cDel.hidden = true;
      var dBadge = document.createElement("span");
      dBadge.className = "od-status-badge od-badge-sale";
      dBadge.setAttribute("data-od-discount", "1");
      dBadge.hidden = true;
      priceRow.appendChild(pSpan);
      priceRow.appendChild(cDel);
      priceRow.appendChild(dBadge);
      buyBox.appendChild(priceRow);

      var metaRow = document.createElement("div");
      metaRow.className = "flex flex-wrap gap-4 text-xs text-od-muted";
      var skuWrap = document.createElement("span");
      skuWrap.textContent = lbl("sku", "SKU") + ": ";
      var skuVal = document.createElement("span");
      skuVal.setAttribute("data-od-sku", "1");
      skuWrap.appendChild(skuVal);
      var stockVal = document.createElement("span");
      stockVal.setAttribute("data-od-stock", "1");
      metaRow.appendChild(skuWrap);
      metaRow.appendChild(stockVal);
      buyBox.appendChild(metaRow);

      (Array.isArray(product.options) ? product.options : []).forEach(function (opt) {
        var og = document.createElement("div");
        og.className = "space-y-1";
        var ol = document.createElement("div");
        ol.className = "text-xs font-medium";
        ol.textContent = opt.name || "";
        var pills = document.createElement("div");
        pills.className = "flex flex-wrap gap-1.5";
        (Array.isArray(opt.values) ? opt.values : []).forEach(function (val) {
          var ob = document.createElement("button");
          ob.type = "button";
          ob.className = "od-opt-pill px-2.5 py-1 text-xs border border-od-border rounded";
          ob.setAttribute("data-od-opt-idx", String(opt.position));
          ob.setAttribute("data-od-opt-val", val);
          ob.textContent = val;
          pills.appendChild(ob);
        });
        og.appendChild(ol);
        og.appendChild(pills);
        buyBox.appendChild(og);
      });

      var actRow = document.createElement("div");
      actRow.className = "flex flex-wrap items-center gap-2 pt-1";
      var stepper = document.createElement("div");
      stepper.className = "inline-flex items-center border border-od-border rounded overflow-hidden";
      var decBtn = document.createElement("button");
      decBtn.type = "button";
      decBtn.className = "px-2.5 py-2 text-sm";
      decBtn.setAttribute("data-od-qty-step", "-1");
      decBtn.textContent = "-";
      var qtyIn = document.createElement("input");
      qtyIn.type = "number";
      qtyIn.className = "w-12 border-x border-od-border px-1 py-2 text-center tabular-nums";
      qtyIn.setAttribute("data-od-qty", "1");
      qtyIn.min = "1";
      qtyIn.max = "999";
      qtyIn.value = "1";
      var incBtn = document.createElement("button");
      incBtn.type = "button";
      incBtn.className = "px-2.5 py-2 text-sm";
      incBtn.setAttribute("data-od-qty-step", "1");
      incBtn.textContent = "+";
      stepper.appendChild(decBtn);
      stepper.appendChild(qtyIn);
      stepper.appendChild(incBtn);

      var addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "px-4 py-2 rounded bg-od-primary text-od-primary-text text-sm font-medium";
      addBtn.setAttribute("data-od-add-to-cart", "1");
      addBtn.textContent = lbl("add_to_cart", "Add to cart");

      var wlBtn = document.createElement("button");
      wlBtn.type = "button";
      wlBtn.className = "od-wishlist-btn";
      wlBtn.setAttribute("data-od-wishlist-toggle", "1");
      wlBtn.setAttribute("data-entry-id", String(product.entry_id));
      wlBtn.setAttribute("aria-pressed", "false");
      wlBtn.textContent = "\u2665";

      var cmpBtn = document.createElement("button");
      cmpBtn.type = "button";
      cmpBtn.className = "od-compare-btn";
      cmpBtn.setAttribute("data-od-compare-toggle", "1");
      cmpBtn.setAttribute("data-entry-id", String(product.entry_id));
      cmpBtn.setAttribute("aria-pressed", "false");
      cmpBtn.textContent = "\u21c4";

      actRow.appendChild(stepper);
      actRow.appendChild(addBtn);
      actRow.appendChild(wlBtn);
      actRow.appendChild(cmpBtn);
      buyBox.appendChild(actRow);

      var buyMsg = document.createElement("p");
      buyMsg.className = "text-sm";
      buyMsg.setAttribute("role", "status");
      buyMsg.setAttribute("data-od-buy-msg", "1");
      buyBox.appendChild(buyMsg);

      if (product.excerpt) {
        var ex = document.createElement("p");
        ex.className = "text-sm text-od-muted";
        ex.textContent = product.excerpt;
        buyBox.appendChild(ex);
      }
      if (isSafeUrl(product.url)) {
        var fullLink = document.createElement("a");
        fullLink.className = "inline-block text-sm underline";
        fullLink.href = product.url;
        fullLink.textContent = lbl("quick_view_full", "View full product");
        buyBox.appendChild(fullLink);
      }

      grid.appendChild(buyBox);
      body.appendChild(grid);

      bindBuyBoxController(buyBox, { currency: product.currency, variants: product.variants }, {
        resolveMainImg: function () { return qvImg; }
      });
      if (wishlistCtrl) wishlistCtrl.syncUi();
      compareSyncFn();
    }

    document.addEventListener("click", async function (ev) {
      var trigger = ev.target.closest("[data-od-quick-view]");
      if (!trigger) return;
      ev.preventDefault();
      var eid = parsePositiveInt(trigger.getAttribute("data-od-quick-view"));
      if (!eid) return;
      var seq = ++qvSeq;
      var dlg = ensureQuickViewDialog();
      var body = dlg.querySelector("[data-od-quick-view-body]");
      openModalDialog(dlg, trigger);
      if (body) {
        clearChildren(body);
        var waitP = document.createElement("p");
        waitP.className = "text-sm text-od-muted py-6 text-center";
        waitP.textContent = lbl("working", "Working...");
        body.appendChild(waitP);
      }
      try {
        var res = await apiJson("/api/public/commerce/products/" + eid + "?locale=" + encodeURIComponent(currentLocale()), { method: "GET" });
        if (seq !== qvSeq || (!dlg.open && !dlg.hasAttribute("open"))) return;
        if (body && res && res.product) {
          renderQuickViewContent(body, res.product);
        }
      } catch (_) {
        if (seq !== qvSeq) return;
        if (body) {
          clearChildren(body);
          var errP = document.createElement("p");
          errP.className = "text-sm text-rose-600 py-6 text-center";
          errP.textContent = lbl("quick_view_error", "Could not load quick view details.");
          body.appendChild(errP);
        }
      }
    });
  }

  function initFlashSaleCountdowns() {
    function pad2(n) { return n < 10 ? ("0" + n) : String(n); }

    function formatRemaining(diffMs) {
      var sec = Math.max(0, Math.floor(diffMs / 1000));
      var d = Math.floor(sec / 86400);
      var h = Math.floor((sec % 86400) / 3600);
      var m = Math.floor((sec % 3600) / 60);
      var s = sec % 60;
      var clock = pad2(h) + ":" + pad2(m) + ":" + pad2(s);
      return lbl("flash_sale_ends_in", "Ends in") + " " + (d > 0 ? (d + "d " + clock) : clock);
    }

    function reconcileCardNode(card, item) {
      var badgeLayer = card.querySelector(".od-card-badges");
      var fsBadge = card.querySelector("[data-od-flash-sale-badge]");
      var saleBadge = card.querySelector(".od-badge-sale");
      var cdEl = card.querySelector("[data-od-countdown-end]");
      if (item.active_flash_sale && item.in_stock) {
        if (fsBadge) {
          fsBadge.textContent = item.active_flash_sale.campaign_name || lbl("flash_sale", "Flash Sale");
          fsBadge.hidden = false;
        }
        if (cdEl) {
          cdEl.removeAttribute("data-od-countdown-expired");
          cdEl.hidden = false;
          cdEl.setAttribute("datetime", item.active_flash_sale.ends_at);
          cdEl.setAttribute("data-od-countdown-end", item.active_flash_sale.ends_at);
          cdEl.setAttribute("data-regular-price", item.regular_price_min_formatted || item.active_flash_sale.regular_price_formatted || "");
        }
      } else {
        if (fsBadge) fsBadge.hidden = true;
        if (cdEl) cdEl.hidden = true;
      }
      if (saleBadge) {
        if (item.discount_percent && item.in_stock) {
          saleBadge.textContent = "-" + item.discount_percent + "%";
          saleBadge.hidden = false;
        } else {
          saleBadge.hidden = true;
        }
      } else if (!badgeLayer && item.discount_percent) {
        // leave static markup structure intact when card badges were disabled
      }
      var priceBox = card.querySelector("[data-od-card-price]") || card.querySelector("div.font-semibold.tabular-nums");
      if (priceBox && item.price_formatted) {
        clearChildren(priceBox);
        priceBox.textContent = item.price_formatted;
        if (item.compare_at_formatted) {
          priceBox.appendChild(document.createTextNode(" "));
          var del = document.createElement("del");
          del.className = "text-xs opacity-60";
          del.textContent = item.compare_at_formatted;
          priceBox.appendChild(del);
        }
      }
    }

    async function refreshExpiredCards(cards) {
      var seen = Object.create(null);
      var ids = [];
      cards.forEach(function (entry) {
        if (entry.eid && !seen[entry.eid]) {
          seen[entry.eid] = true;
          ids.push(entry.eid);
        }
      });
      for (var off = 0; off < ids.length; off += 24) {
        var chunk = ids.slice(off, off + 24);
        try {
          var res = await apiJson("/api/public/commerce/products/batch?ids=" + encodeURIComponent(chunk.join(",")) + "&locale=" + encodeURIComponent(currentLocale()), { method: "GET" });
          var byId = Object.create(null);
          (res && res.items || []).forEach(function (p) { byId[p.entry_id] = p; });
          cards.forEach(function (entry) {
            if (byId[entry.eid]) reconcileCardNode(entry.card, byId[entry.eid]);
          });
        } catch (_) {}
      }
      if (ids.length) tick();
    }

    function tick() {
      var activeCount = 0;
      var expiredBoxes = [];
      var expiredCards = [];
      var now = Date.now();
      document.querySelectorAll("[data-od-countdown-end]:not([data-od-countdown-expired])").forEach(function (el) {
        var raw = (el.getAttribute("data-od-countdown-end") || "").trim();
        if (!raw) return;
        var endMs = Date.parse(raw);
        if (!Number.isFinite(endMs)) return;
        var diff = endMs - now;
        if (diff > 0) {
          el.hidden = false;
          el.textContent = formatRemaining(diff);
          activeCount++;
          return;
        }
        el.setAttribute("data-od-countdown-expired", "1");
        el.textContent = "";
        el.hidden = true;
        var box = el.closest("[data-od-buy-box]");
        if (box) {
          if (typeof box._odRefreshProduct === "function" && expiredBoxes.indexOf(box) === -1) {
            expiredBoxes.push(box);
          }
          return;
        }
        var card = el.closest(".od-product-card");
        if (card) {
          var badge = card.querySelector("[data-od-flash-sale-badge]");
          if (badge) badge.hidden = true;
          var regPrice = el.getAttribute("data-regular-price");
          var priceBox = card.querySelector("[data-od-card-price]") || card.querySelector("div.font-semibold.tabular-nums");
          if (priceBox && regPrice) {
            clearChildren(priceBox);
            priceBox.textContent = regPrice;
          }
          var cardEntryNode = card.querySelector("[data-entry-id]");
          var eid = parsePositiveInt(el.getAttribute("data-entry-id") || card.getAttribute("data-entry-id") || (cardEntryNode && cardEntryNode.getAttribute("data-entry-id")));
          if (eid) expiredCards.push({ eid: eid, card: card });
        }
      });

      if (activeCount > 0 && !countdownTimer) {
        countdownTimer = setInterval(tick, 1000);
      } else if (activeCount === 0 && countdownTimer) {
        clearInterval(countdownTimer);
        countdownTimer = null;
      }
      expiredBoxes.forEach(function (box) { box._odRefreshProduct(); });
      if (expiredCards.length) refreshExpiredCards(expiredCards);
    }

    countdownTickFn = tick;
    tick();
  }

  function initCopyButtons() {
    document.addEventListener("click", async function (ev) {
      var btn = ev.target.closest("[data-od-copy]");
      if (!btn) return;
      var text = btn.getAttribute("data-od-copy") || "";
      if (!text) return;
      try {
        if (navigator.clipboard && navigator.clipboard.writeText) {
          await navigator.clipboard.writeText(text);
        } else {
          var ta = document.createElement("textarea");
          ta.value = text;
          ta.style.position = "fixed";
          ta.style.opacity = "0";
          document.body.appendChild(ta);
          ta.select();
          document.execCommand("copy");
          ta.remove();
        }
        var orig = btn.getAttribute("data-orig-label") || btn.textContent;
        btn.setAttribute("data-orig-label", orig);
        btn.textContent = btn.getAttribute("data-copied-label") || lbl("copied", "Copied!");
        setTimeout(function () { btn.textContent = orig; }, 1800);
      } catch (_) {}
    });
  }

  function buildReviewCard(rv, verifiedLabel, replyLabel) {
    var art = document.createElement("article");
    art.className = "border border-od-border rounded-lg p-4 space-y-2";
    var top = document.createElement("div");
    top.className = "flex flex-wrap items-center justify-between gap-2 text-sm";
    var left = document.createElement("div");
    left.className = "flex items-center gap-2.5";
    var av = document.createElement("span");
    av.className = "w-7 h-7 rounded-full bg-od-surface-alt border border-od-border inline-flex items-center justify-center text-xs font-semibold shrink-0";
    av.setAttribute("aria-hidden", "true");
    av.textContent = String(rv.author_name || "?").trim().charAt(0).toUpperCase() || "?";
    var stars = document.createElement("span");
    stars.className = "font-semibold text-amber-500";
    var rating = Math.max(1, Math.min(5, Number(rv.rating || 5)));
    var starText = "";
    for (var i = 0; i < 5; i++) starText += i < rating ? "\u2605" : "\u2606";
    stars.textContent = starText;
    var author = document.createElement("span");
    author.className = "font-medium";
    author.textContent = rv.author_name || "";
    left.appendChild(av);
    left.appendChild(stars);
    left.appendChild(author);
    if (rv.verified_purchase) {
      var badge = document.createElement("span");
      badge.className = "text-xs font-medium px-2 py-0.5 rounded border border-od-border";
      badge.textContent = verifiedLabel || "Verified buyer";
      left.appendChild(badge);
    }
    var date = document.createElement("time");
    date.className = "text-xs opacity-70";
    date.textContent = String(rv.created_at || "").slice(0, 10);
    top.appendChild(left);
    top.appendChild(date);
    art.appendChild(top);
    if (rv.title) {
      var titleEl = document.createElement("div");
      titleEl.className = "font-medium mt-1";
      titleEl.textContent = rv.title;
      art.appendChild(titleEl);
    }
    var bodyEl = document.createElement("p");
    bodyEl.className = "text-sm whitespace-pre-line";
    bodyEl.textContent = rv.body || "";
    art.appendChild(bodyEl);
    if (rv.admin_reply) {
      var rep = document.createElement("div");
      rep.className = "mt-2 pl-3 border-l-2 border-od-border text-sm opacity-90";
      var strong = document.createElement("strong");
      strong.textContent = (replyLabel || "Store reply") + ": ";
      rep.appendChild(strong);
      rep.appendChild(document.createTextNode(rv.admin_reply));
      art.appendChild(rep);
    }
    return art;
  }

  function initProductReviews() {
    document.querySelectorAll("[data-od-reviews]").forEach(function (root) {
      var entryId = root.getAttribute("data-entry-id");
      if (!entryId) return;
      var verifiedLabel = root.getAttribute("data-verified-label") || "Verified buyer";
      var replyLabel = root.getAttribute("data-reply-label") || "Store reply";
      var listEl = root.querySelector("[data-od-reviews-list]");
      var moreBtn = root.querySelector("[data-od-reviews-more]");
      if (moreBtn && listEl) {
        moreBtn.addEventListener("click", async function () {
          var limit = Number(moreBtn.getAttribute("data-limit") || root.getAttribute("data-limit") || 10);
          var offset = Number(moreBtn.getAttribute("data-offset") || 0);
          moreBtn.disabled = true;
          try {
            var res = await apiJson(
              "/api/public/commerce/products/" + encodeURIComponent(entryId) + "/reviews?limit=" + encodeURIComponent(limit) + "&offset=" + encodeURIComponent(offset),
              { method: "GET" }
            );
            var items = Array.isArray(res && res.items) ? res.items : [];
            items.forEach(function (rv) { listEl.appendChild(buildReviewCard(rv, verifiedLabel, replyLabel)); });
            var nextOffset = offset + items.length;
            moreBtn.setAttribute("data-offset", String(nextOffset));
            if (items.length === 0 || nextOffset >= Number(res && res.total || 0)) moreBtn.hidden = true;
          } catch (_) {
          } finally {
            moreBtn.disabled = false;
          }
        });
      }
      var form = root.querySelector("[data-od-review-form]");
      if (form) {
        var selectEl = form.querySelector('select[name="rating"]');
        var pickerEl = form.querySelector("[data-od-star-picker]");
        function syncStars(val) {
          if (!pickerEl) return;
          var n = Math.max(1, Math.min(5, Number(val || 5)));
          pickerEl.querySelectorAll("[data-rating-val]").forEach(function (sb) {
            var sv = Number(sb.getAttribute("data-rating-val") || 0);
            sb.setAttribute("aria-pressed", sv === n ? "true" : "false");
            sb.setAttribute("data-active", sv <= n ? "1" : "0");
          });
        }
        if (pickerEl && selectEl) {
          syncStars(selectEl.value || "5");
          pickerEl.addEventListener("click", function (ev) {
            var sb = ev.target.closest("[data-rating-val]");
            if (!sb) return;
            selectEl.value = sb.getAttribute("data-rating-val") || "5";
            syncStars(selectEl.value);
          });
          selectEl.addEventListener("change", function () { syncStars(selectEl.value); });
          form.addEventListener("reset", function () {
            window.requestAnimationFrame(function () { syncStars(selectEl.value || "5"); });
          });
        }
        form.addEventListener("submit", async function (ev) {
          ev.preventDefault();
          var msg = form.querySelector("[data-od-review-msg]");
          var btn = form.querySelector("button[type=submit]");
          if (btn) btn.disabled = true;
          if (msg) msg.textContent = "";
          try {
            var fd = new FormData(form);
            var me = await getCustomerMe();
            var hdrs = { "Content-Type": "application/json", "Accept": "application/json" };
            if (me && me.csrf_token) hdrs["x-customer-csrf"] = me.csrf_token;
            var payload = {
              rating: Number(fd.get("rating") || 5),
              author_name: String(fd.get("author_name") || "").trim(),
              title: String(fd.get("title") || "").trim() || null,
              body: String(fd.get("body") || "").trim()
            };
            var rawEmail = String(fd.get("author_email") || "").trim();
            if (rawEmail) payload.author_email = rawEmail;
            var res = await apiJson("/api/public/commerce/products/" + encodeURIComponent(entryId) + "/reviews", { method: "POST", headers: hdrs, body: JSON.stringify(payload) });
            if (res && res.status === "approved" && res.review && listEl) {
              var empty = listEl.querySelector("[data-od-reviews-empty]");
              if (empty) empty.remove();
              listEl.prepend(buildReviewCard(res.review, verifiedLabel, replyLabel));
              var cntEl = root.querySelector("[data-od-reviews-count]");
              if (cntEl) cntEl.textContent = String(Number(cntEl.textContent || "0") + 1);
              if (msg) msg.textContent = form.getAttribute("data-approved-msg") || "Thank you! Your review has been published.";
            } else if (msg) {
              msg.textContent = form.getAttribute("data-pending-msg") || "Thank you! Your review is awaiting moderation.";
            }
            form.reset();
          } catch (err) {
            if (msg) msg.textContent = err.message;
          } finally {
            if (btn) btn.disabled = false;
          }
        });
      }
    });
  }

  function initProductSearch() {
    document.querySelectorAll("[data-od-product-search]").forEach(function (box) {
      var input = box.querySelector("[data-od-product-search-input]");
      var clearBtn = box.querySelector("[data-od-product-search-clear]");
      var results = box.querySelector("[data-od-product-search-results]");
      var live = box.getAttribute("data-live") !== "0";
      var locale = box.getAttribute("data-locale") || shellCfg.locale || "vi";
      if (!input) return;

      var timer = null;
      var ctrl = null;

      function hideResults() {
        if (results) results.hidden = true;
      }

      function renderResults(q, data) {
        if (!results) return;
        clearChildren(results);
        var items = Array.isArray(data && data.items) ? data.items : [];
        if (!items.length) {
          var empty = document.createElement("div");
          empty.className = "p-3 text-sm text-od-muted";
          empty.textContent = lbl("search_empty", "No matching products found.");
          results.appendChild(empty);
          results.hidden = false;
          return;
        }
        items.forEach(function (it) {
          var a = document.createElement("a");
          a.className = "flex items-center gap-3 p-2.5 hover:bg-od-surface-alt border-b border-od-border no-underline text-od-text";
          a.href = safeUrlOr(it.url, safeUrlOr(shellCfg.shop_url, "/shop"));
          if (isSafeUrl(it.thumbnail_url)) {
            var img = document.createElement("img");
            img.src = it.thumbnail_url;
            img.alt = "";
            img.className = "w-10 h-10 rounded object-cover shrink-0 bg-od-surface-alt";
            a.appendChild(img);
          }
          var meta = document.createElement("div");
          meta.className = "min-w-0 flex-1";
          var ttl = document.createElement("div");
          ttl.className = "text-sm font-medium truncate";
          ttl.textContent = it.title || "";
          var pr = document.createElement("div");
          pr.className = "text-xs text-od-muted tabular-nums";
          pr.textContent = it.price_formatted || "";
          meta.appendChild(ttl);
          meta.appendChild(pr);
          a.appendChild(meta);
          results.appendChild(a);
        });
        var shopUrl = safeUrlOr(data && data.shop_url, safeUrlOr(shellCfg.shop_url, "/shop"));
        var sep = shopUrl.indexOf("?") >= 0 ? "&" : "?";
        var allLink = document.createElement("a");
        allLink.className = "block p-2.5 text-center text-xs font-semibold text-od-primary hover:underline no-underline";
        allLink.href = shopUrl + sep + "q=" + encodeURIComponent(q);
        allLink.textContent = lbl("search_view_all", "View all results");
        results.appendChild(allLink);
        results.hidden = false;
      }

      if (clearBtn) {
        clearBtn.hidden = !input.value.trim();
        clearBtn.addEventListener("click", function () {
          input.value = "";
          clearBtn.hidden = true;
          hideResults();
          input.focus();
        });
      }

      input.addEventListener("input", function () {
        var q = input.value.trim();
        if (clearBtn) clearBtn.hidden = !q;
        if (!live || !results) return;
        if (timer) window.clearTimeout(timer);
        if (!q) {
          if (ctrl) ctrl.abort();
          hideResults();
          return;
        }
        timer = window.setTimeout(async function () {
          if (ctrl) ctrl.abort();
          ctrl = typeof AbortController === "function" ? new AbortController() : null;
          try {
            var url = "/api/public/commerce/products?q=" + encodeURIComponent(q) + "&locale=" + encodeURIComponent(locale) + "&limit=6";
            var data = await apiJson(url, { method: "GET", signal: ctrl ? ctrl.signal : undefined });
            renderResults(q, data);
          } catch (err) {
            if (!err || err.name !== "AbortError") hideResults();
          }
        }, 250);
      });

      input.addEventListener("keydown", function (ev) {
        if (ev.key === "Escape") hideResults();
      });

      document.addEventListener("click", function (ev) {
        if (!box.contains(ev.target)) hideResults();
      });
    });
  }

  document.addEventListener("DOMContentLoaded", function () {
    initGlobalCartControls();
    var current = new URLSearchParams(location.search);
    function catalogKey(key) {
      return /^(?:attr\.[a-z0-9-]{1,64}|brand|collection|stars|sort|category|tag|q|in_stock|on_sale|min_price|max_price)$/.test(key);
    }
    document.querySelectorAll("form[data-od-facets]").forEach(function (form) {
      var owned = new Set(Array.from(form.elements).map(function (el) { return el.name; }));
      current.forEach(function (value, key) {
        if (!catalogKey(key)) return;
        if (!owned.has(key)) {
          var input = document.createElement("input");
          input.type = "hidden";
          input.name = key;
          input.value = value;
          form.appendChild(input);
        } else {
          Array.from(form.elements).filter(function (el) { return el.name === key; }).forEach(function (el) {
            if (el.type === "checkbox") el.checked = current.getAll(key).join(",").split(",").includes(el.value);
            else if (el.type === "radio") el.checked = el.value === value;
            else el.value = value;
          });
        }
      });
      if (form.getAttribute("data-od-auto-submit") === "1") {
        form.addEventListener("change", function () {
          if (typeof form.requestSubmit === "function") form.requestSubmit();
          else form.submit();
        });
      }
      var drawer = form.querySelector("details");
      if (drawer && !form.closest("[data-od-filter-drawer]") && window.matchMedia("(max-width: 640px)").matches) {
        drawer.open = false;
      }
    });
    document.querySelectorAll("[data-od-filter-drawer]").forEach(function (shell) {
      var openBtn = shell.querySelector("[data-od-filter-drawer-open]");
      var slot = shell.querySelector("[data-od-filter-drawer-slot]");
      var dlg = shell.querySelector("dialog[data-od-filter-drawer-dialog]");
      var body = shell.querySelector("[data-od-filter-drawer-body]");
      var form = slot && slot.querySelector("form[data-od-facets]");
      if (!openBtn || !slot || !dlg || !body || !form) return;
      shell.setAttribute("data-od-filter-drawer-ready", "1");
      wireDialogDismiss(dlg);
      dlg.addEventListener("close", function () {
        if (form.parentNode !== slot) slot.appendChild(form);
      });
      openBtn.addEventListener("click", function () {
        if (form.parentNode !== body) body.appendChild(form);
        var details = form.querySelector("details");
        if (details) details.open = true;
        openModalDialog(dlg, openBtn);
      });
    });
    document.querySelectorAll("[data-od-active-filters]").forEach(function (nav) {
      if (nav.hasAttribute("data-od-ssr-chips")) return;
      var rootLink = nav.querySelector("a");
      if (!rootLink) return;
      current.forEach(function (value, key) {
        if (!catalogKey(key) || key === "sort" || !value) return;
        value.split(",").forEach(function (part) {
          var params = new URLSearchParams();
          current.forEach(function (v,k) {
            if (k !== key && catalogKey(k)) params.append(k,v);
          });
          current.getAll(key).join(",").split(",").forEach(function (v) {
            if (v !== part) params.append(key,v);
          });
          var qs = params.toString();
          var a = document.createElement("a");
          a.href = rootLink.pathname + (qs ? "?" + qs : "");
          a.textContent = " \u00d7 " + part;
          nav.appendChild(a);
        });
      });
    });
    document.querySelectorAll("[data-od-product-context]").forEach(function (root) {
      var form = root.querySelector("form");
      if (!form) return;
      var selector = form.querySelector("select[name=variant_id]");
      var submitBtns = form.querySelectorAll("button[type=submit]");
      var actionBtns = form.querySelectorAll("button[type=submit], button[data-od-buy-now]");
      var preview = submitBtns.length > 0 && Array.from(submitBtns).every(function (b) { return b.disabled; });
      var output = form.querySelector("output");
      var pending = false;
      function syncCardPills(option) {
        var pills = form.querySelectorAll("[data-od-card-opt-idx]");
        if (!pills.length || !selector) return;
        var cur = [
          (option && option.dataset.opt1) || "",
          (option && option.dataset.opt2) || "",
          (option && option.dataset.opt3) || ""
        ];
        var optsArr = Array.from(selector.options);
        pills.forEach(function (btn) {
          var idx = parseInt(btn.getAttribute("data-od-card-opt-idx") || "0", 10);
          var val = btn.getAttribute("data-od-card-opt-val") || "";
          var active = cur[idx] === val;
          var key = "opt" + String(idx + 1);
          var avail = optsArr.some(function (o) {
            if (o.disabled || (o.dataset[key] || "") !== val) return false;
            for (var i = 0; i < 3; i++) {
              var k2 = "opt" + String(i + 1);
              if (i !== idx && cur[i] && (o.dataset[k2] || "") !== cur[i]) return false;
            }
            return true;
          });
          btn.setAttribute("aria-pressed", active ? "true" : "false");
          btn.classList.toggle("od-opt-active", active);
          btn.classList.toggle("od-opt-unavailable", !avail);
          btn.setAttribute("aria-disabled", avail ? "false" : "true");
        });
      }
      function update(userInitiated) {
        var option = selector && selector.selectedOptions[0];
        var disabled = preview || pending || (selector && (!option || option.disabled));
        actionBtns.forEach(function (b) { b.disabled = Boolean(disabled); });
        if (!option) {
          syncCardPills(null);
          return;
        }
        syncCardPills(option);
        root.querySelectorAll("[data-od-condition]").forEach(function (el) {
          var match = el.dataset.odCondition === "on_sale" ? option.dataset.sale === "true" : !option.disabled;
          el.hidden = match === (el.dataset.negate === "true");
        });
        root.querySelectorAll("[data-od-field-values]").forEach(function (el) {
          el.textContent = JSON.parse(el.dataset.odFieldValues)[option.value] || "";
        });
        ["price", "compare", "discount", "sku"].forEach(function (key) {
          root.querySelectorAll("[data-od-card-" + key + "]").forEach(function (el) {
            var txt = option.dataset[key] || "";
            el.textContent = txt;
            if (key === "compare" || key === "discount") el.hidden = !txt;
          });
        });
        root.querySelectorAll("[data-od-card-stock]").forEach(function (el) {
          el.textContent = option.disabled ? el.dataset.off : el.dataset.on;
        });
        var wlToggle = root.querySelector("[data-od-wishlist-toggle]");
        if (wlToggle) wlToggle.setAttribute("data-variant-id", option.value);
        if (userInitiated) {
          root.querySelectorAll("[data-od-card-image],[data-od-gallery-main]").forEach(function (img) {
            if (!img.dataset.initialImage) img.dataset.initialImage = img.src;
            img.src = option.dataset.image || img.dataset.initialImage;
          });
        }
      }
      async function submitCardCart(redirectCheckout) {
        if (pending || preview || !form.elements.variant_id) return;
        pending = true;
        update(false);
        try {
          var cart = await apiJson("/api/public/commerce/cart/items", {
            method: "POST", body: JSON.stringify({
              variant_id: Number(form.elements.variant_id.value),
              qty: Number((form.elements.qty && form.elements.qty.value) || 1)
            })
          });
          window.dispatchEvent(new CustomEvent("od:cart-updated", {detail: cart}));
          if (redirectCheckout) {
            window.location.assign(safeUrlOr(shellCfg.checkout_url, "/checkout"));
            return;
          }
          if (output) output.textContent = lbl("added_to_cart", "Added to cart");
        } catch (err) {
          if (output) output.textContent = err.message;
        } finally {
          pending = false;
          update(false);
        }
      }
      if (selector) selector.addEventListener("change", function () { update(true); });
      form.addEventListener("click", function (ev) {
        var optBtn = ev.target.closest("[data-od-card-opt-idx]");
        if (optBtn && selector) {
          var idx = parseInt(optBtn.getAttribute("data-od-card-opt-idx") || "0", 10);
          var val = optBtn.getAttribute("data-od-card-opt-val") || "";
          var curOpt = selector.selectedOptions[0];
          var cur = [
            (curOpt && curOpt.dataset.opt1) || "",
            (curOpt && curOpt.dataset.opt2) || "",
            (curOpt && curOpt.dataset.opt3) || ""
          ];
          cur[idx] = val;
          var optsArr = Array.from(selector.options);
          var match = optsArr.find(function (o) {
            return (o.dataset.opt1 || "") === cur[0]
              && (o.dataset.opt2 || "") === cur[1]
              && (o.dataset.opt3 || "") === cur[2];
          }) || optsArr.find(function (o) {
            return !o.disabled && (o.dataset["opt" + String(idx + 1)] || "") === val;
          }) || optsArr.find(function (o) {
            return (o.dataset["opt" + String(idx + 1)] || "") === val;
          });
          if (match) {
            selector.value = match.value;
            update(true);
          }
          return;
        }
        var stepBtn = ev.target.closest("[data-od-qty-step]");
        if (stepBtn) {
          var delta = parseInt(stepBtn.getAttribute("data-od-qty-step") || "0", 10);
          var qtyEl = form.querySelector("input[name=qty]");
          if (qtyEl) {
            var maxVal = parseInt(qtyEl.max || "999", 10) || 999;
            var next = Math.max(1, Math.min(maxVal, (parseInt(qtyEl.value || "1", 10) || 1) + delta));
            qtyEl.value = String(next);
          }
          return;
        }
        var buyNowBtn = ev.target.closest("[data-od-buy-now]");
        if (buyNowBtn) {
          ev.preventDefault();
          submitCardCart(true);
        }
      });
      update(false);
      form.addEventListener("submit", function (event) {
        event.preventDefault();
        submitCardCart(false);
      });
    });
    document.querySelectorAll("[data-od-buy-box]").forEach(initBuyBox);
    initGalleries();
    initProductSliders();
    initCartPage();
    initCheckoutPage();
    initOrderLookupPage();
    initAccountPages();
    initDownloadButtons();
    initCopyButtons();
    initProductReviews();
    initProductSearch();
    initWishlist();
    initCompare();
    initQuickView();
    initFlashSaleCountdowns();
    recordRecentlyViewed();
    initRecentlyViewedBlocks();
  });

  function readRecentlyViewedIds() {
    var raw = readStorageJson(RECENTLY_VIEWED_KEY, []);
    if (!Array.isArray(raw)) return [];
    var out = [];
    for (var i = 0; i < raw.length && out.length < MAX_RECENTLY_VIEWED; i++) {
      var id = parsePositiveInt(raw[i]);
      if (id && out.indexOf(id) === -1) out.push(id);
    }
    return out;
  }

  function recordRecentlyViewed() {
    var el = document.querySelector("[data-od-buy-box][data-entry-id], [data-od-product-gallery][data-entry-id]");
    if (!el) return;
    var eid = parsePositiveInt(el.getAttribute("data-entry-id"));
    if (!eid) return;
    var next = [eid];
    readRecentlyViewedIds().forEach(function (id) {
      if (id !== eid && next.length < MAX_RECENTLY_VIEWED) next.push(id);
    });
    writeStorageJson(RECENTLY_VIEWED_KEY, next);
  }

  function aspectClassForRatio(ratio) {
    if (ratio === "3_4") return "aspect-[3/4]";
    if (ratio === "4_5") return "aspect-[4/5]";
    if (ratio === "4_3") return "aspect-[4/3]";
    if (ratio === "16_9") return "aspect-video";
    return "aspect-square";
  }

  function buildRecentlyViewedCard(item, cfg, isSlider) {
    var article = document.createElement("article");
    var surfCls = cfg.card_surface === "flat"
      ? "bg-od-surface"
      : (cfg.card_surface === "elevated" ? "border border-od-border bg-od-surface shadow-sm" : "border border-od-border bg-od-surface");
    article.className = "od-product-card group " + surfCls + " rounded-lg overflow-hidden flex flex-col" + (isSlider ? " od-product-slide shrink-0" : "");

    var href = safeUrlOr(item.url, "#");
    var mediaWrap = document.createElement("div");
    mediaWrap.className = "relative " + aspectClassForRatio(cfg.aspect_ratio) + " overflow-hidden bg-od-surface-alt";
    var imgLink = document.createElement("a");
    imgLink.href = href;
    imgLink.className = "block w-full h-full";
    if (isSafeUrl(item.thumbnail_url)) {
      var img = document.createElement("img");
      img.className = "w-full h-full object-cover transition-transform duration-300 group-hover:scale-105";
      img.src = item.thumbnail_url;
      img.alt = item.title || "";
      imgLink.appendChild(img);
    } else {
      var ph = document.createElement("div");
      ph.className = "w-full h-full bg-od-surface-alt";
      imgLink.appendChild(ph);
    }
    mediaWrap.appendChild(imgLink);

    if (cfg.show_badges !== false) {
      var badges = document.createElement("div");
      badges.className = "od-card-badges";
      if (!item.in_stock) {
        var so = document.createElement("span");
        so.className = "od-status-badge od-badge-soldout";
        so.textContent = lbl("sold_out", "Sold out");
        badges.appendChild(so);
      } else {
        if (item.active_flash_sale && item.active_flash_sale.campaign_name) {
          var fsb = document.createElement("span");
          fsb.className = "od-status-badge od-badge-flash";
          fsb.textContent = item.active_flash_sale.campaign_name;
          badges.appendChild(fsb);
        }
        if (item.discount_percent) {
          var sb = document.createElement("span");
          sb.className = "od-status-badge od-badge-sale";
          sb.textContent = "-" + item.discount_percent + "%";
          badges.appendChild(sb);
        }
      }
      if (badges.children.length) mediaWrap.appendChild(badges);
    }

    if (cfg.show_wishlist || cfg.show_compare || cfg.show_quick_view) {
      var actWrap = document.createElement("div");
      actWrap.className = "od-card-actions";
      if (cfg.show_wishlist) {
        var wBtn = document.createElement("button");
        wBtn.type = "button";
        wBtn.className = "od-wishlist-btn";
        wBtn.setAttribute("data-od-wishlist-toggle", "");
        wBtn.setAttribute("data-entry-id", String(item.entry_id));
        if (item.product_kind === "simple" && item.default_variant_id) {
          wBtn.setAttribute("data-variant-id", String(item.default_variant_id));
        }
        wBtn.setAttribute("aria-pressed", "false");
        wBtn.setAttribute("aria-label", lbl("wishlist_add", "Add to wishlist"));
        wBtn.textContent = "\u2661";
        actWrap.appendChild(wBtn);
      }
      if (cfg.show_compare) {
        var cBtn = document.createElement("button");
        cBtn.type = "button";
        cBtn.className = "od-compare-btn";
        cBtn.setAttribute("data-od-compare-toggle", "");
        cBtn.setAttribute("data-entry-id", String(item.entry_id));
        cBtn.setAttribute("aria-pressed", "false");
        cBtn.setAttribute("aria-label", lbl("compare_add", "Compare product"));
        cBtn.textContent = "\u21c4";
        actWrap.appendChild(cBtn);
      }
      if (cfg.show_quick_view) {
        var qvBtn = document.createElement("button");
        qvBtn.type = "button";
        qvBtn.className = "od-quick-view-btn";
        qvBtn.setAttribute("data-od-quick-view", String(item.entry_id));
        qvBtn.setAttribute("aria-haspopup", "dialog");
        qvBtn.textContent = lbl("quick_view", "Quick view");
        actWrap.appendChild(qvBtn);
      }
      mediaWrap.appendChild(actWrap);
    }
    article.appendChild(mediaWrap);

    var body = document.createElement("div");
    body.className = "p-4 space-y-2 flex-1 flex flex-col justify-between";
    var top = document.createElement("div");
    top.className = "space-y-1";
    if (cfg.show_category && item.primary_category && item.primary_category.name) {
      var catEl = document.createElement("a");
      catEl.href = safeUrlOr(item.primary_category.url, "#");
      catEl.className = "text-xs text-od-muted hover:underline no-underline";
      catEl.textContent = item.primary_category.name;
      top.appendChild(catEl);
    }
    var h3 = document.createElement("h3");
    h3.className = "font-semibold text-base leading-snug";
    var tLink = document.createElement("a");
    tLink.href = href;
    tLink.className = "hover:underline";
    tLink.textContent = item.title || "";
    h3.appendChild(tLink);
    top.appendChild(h3);

    if (cfg.show_rating !== false && item.review_count > 0 && item.rating_avg != null) {
      var rat = document.createElement("div");
      rat.className = "text-xs text-od-muted flex items-center gap-1";
      rat.textContent = "\u2605 " + Number(item.rating_avg).toFixed(1) + " (" + item.review_count + ")";
      top.appendChild(rat);
    }
    if (item.in_stock && item.active_flash_sale && item.active_flash_sale.ends_at) {
      var tm = document.createElement("time");
      tm.className = "od-flash-countdown text-xs text-od-muted tabular-nums";
      tm.setAttribute("data-entry-id", String(item.entry_id));
      tm.setAttribute("datetime", item.active_flash_sale.ends_at);
      tm.setAttribute("data-od-countdown-end", item.active_flash_sale.ends_at);
      top.appendChild(tm);
    }
    body.appendChild(top);

    var bot = document.createElement("div");
    bot.className = "space-y-2.5 pt-1";
    var pRow = document.createElement("div");
    pRow.className = "text-sm font-semibold tabular-nums";
    pRow.textContent = item.price_formatted || "";
    if (item.compare_at_formatted) {
      var del = document.createElement("del");
      del.className = "text-xs opacity-60 ml-1";
      del.textContent = item.compare_at_formatted;
      pRow.appendChild(del);
    }
    bot.appendChild(pRow);

    if (cfg.show_quick_add !== false) {
      if (!item.in_stock) {
        var dBtn = document.createElement("button");
        dBtn.type = "button";
        dBtn.disabled = true;
        dBtn.className = "w-full px-3 py-2 rounded border border-od-border text-xs font-medium opacity-50 cursor-not-allowed";
        dBtn.textContent = lbl("sold_out", "Sold out");
        bot.appendChild(dBtn);
      } else if (item.product_kind === "simple" && item.default_variant_id) {
        var qa = document.createElement("button");
        qa.type = "button";
        qa.className = "w-full px-3 py-2 rounded bg-od-primary text-od-primary-text text-xs font-medium hover:opacity-90";
        qa.setAttribute("data-od-quick-add", String(item.default_variant_id));
        qa.textContent = lbl("quick_add", "Quick add");
        bot.appendChild(qa);
      } else {
        var selA = document.createElement("a");
        selA.href = href;
        selA.className = "block w-full text-center px-3 py-2 rounded border border-od-border text-xs font-medium hover:bg-od-surface-alt no-underline";
        selA.textContent = lbl("select_options", "Select options");
        bot.appendChild(selA);
      }
    }
    body.appendChild(bot);
    article.appendChild(body);
    return article;
  }

  function renderRecentlyViewedEmpty(sec, cfg) {
    if (cfg.hide_if_empty !== false) {
      sec.hidden = true;
      return;
    }
    clearChildren(sec);
    if (cfg.heading) {
      var h2 = document.createElement("h2");
      h2.className = "text-2xl font-bold mb-4";
      h2.textContent = cfg.heading;
      sec.appendChild(h2);
    }
    var p = document.createElement("p");
    p.className = "opacity-70";
    p.textContent = cfg.empty_message || lbl("empty_products", "No recently viewed products.");
    sec.appendChild(p);
    sec.hidden = false;
  }

  async function initRecentlyViewedBlocks() {
    var sections = document.querySelectorAll("[data-od-recently-viewed]");
    if (!sections.length) return;
    var allIds = readRecentlyViewedIds();
    await Promise.all(Array.prototype.map.call(sections, async function (sec) {
      var cfg = {};
      try { cfg = JSON.parse(sec.getAttribute("data-config") || "{}"); } catch (_) {}
      var limit = Math.max(1, Math.min(MAX_RECENTLY_VIEWED, parsePositiveInt(sec.getAttribute("data-limit")) || 8));
      var excl = parsePositiveInt(sec.getAttribute("data-exclude-id"));
      var ids = allIds.filter(function (id) { return !excl || id !== excl; }).slice(0, limit);
      if (!ids.length) {
        renderRecentlyViewedEmpty(sec, cfg);
        return;
      }
      var loc = sec.getAttribute("data-locale") || currentLocale();
      var res;
      try {
        res = await apiJson("/api/public/commerce/products/batch?ids=" + encodeURIComponent(ids.join(",")) + "&locale=" + encodeURIComponent(loc), { method: "GET" });
      } catch (_) {
        renderRecentlyViewedEmpty(sec, cfg);
        return;
      }
      var byId = Object.create(null);
      (res && Array.isArray(res.items) ? res.items : []).forEach(function (it) {
        byId[it.entry_id] = it;
      });
      var ordered = [];
      ids.forEach(function (id) { if (byId[id]) ordered.push(byId[id]); });
      if (!ordered.length) {
        renderRecentlyViewedEmpty(sec, cfg);
        return;
      }

      clearChildren(sec);
      var layout = sec.getAttribute("data-layout") || "grid";
      var isSlider = layout === "slider";
      if (cfg.heading || (isSlider && cfg.show_arrows !== false)) {
        var hdr = document.createElement("div");
        hdr.className = "flex flex-wrap items-center justify-between gap-4 mb-6";
        if (cfg.heading) {
          var h2 = document.createElement("h2");
          h2.className = "text-2xl font-bold";
          h2.textContent = cfg.heading;
          hdr.appendChild(h2);
        }
        if (isSlider && cfg.show_arrows !== false) {
          var ctrl = document.createElement("div");
          ctrl.className = "flex items-center gap-2";
          var prev = document.createElement("button");
          prev.type = "button";
          prev.className = "od-slider-btn";
          prev.setAttribute("data-od-slider-prev", "");
          prev.setAttribute("aria-label", lbl("prev", "Previous"));
          prev.textContent = "\u2039";
          var next = document.createElement("button");
          next.type = "button";
          next.className = "od-slider-btn";
          next.setAttribute("data-od-slider-next", "");
          next.setAttribute("aria-label", lbl("next", "Next"));
          next.textContent = "\u203a";
          ctrl.appendChild(prev);
          ctrl.appendChild(next);
          hdr.appendChild(ctrl);
        }
        sec.appendChild(hdr);
      }

      var track = document.createElement("div");
      if (isSlider) {
        track.className = "od-product-slider";
        track.setAttribute("data-od-product-slider", "");
        track.setAttribute("data-cols", String(cfg.cols_d || 4));
        track.setAttribute("data-loop", String(Boolean(cfg.loop)));
        track.setAttribute("data-autoplay", String(cfg.autoplay_seconds || 0));
        track.setAttribute("data-show-dots", String(cfg.show_dots !== false));
      } else if (layout === "row") {
        track.className = "od-product-row";
        track.setAttribute("data-cols", String(cfg.cols_d || 4));
        track.setAttribute("data-cols-tablet", String(cfg.cols_t || 2));
      } else {
        var gridCls = Array.isArray(cfg.cols_grid_cls) ? cfg.cols_grid_cls.join(" ") : "grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4";
        track.className = "od-cols-grid " + gridCls;
      }
      var gaps = Array.isArray(cfg.gap_px) ? cfg.gap_px : [24, 24, 24];
      track.style.setProperty("--od-cols-d", String(cfg.cols_d || 4));
      track.style.setProperty("--od-cols-t", String(cfg.cols_t || 2));
      track.style.setProperty("--od-cols-m", String(cfg.cols_m || 1));
      track.style.setProperty("--od-gap-d", (gaps[0] || 24) + "px");
      track.style.setProperty("--od-gap-t", (gaps[1] || 24) + "px");
      track.style.setProperty("--od-gap-m", (gaps[2] || 24) + "px");

      ordered.forEach(function (it) {
        track.appendChild(buildRecentlyViewedCard(it, cfg, isSlider));
      });
      sec.appendChild(track);
      if (isSlider && cfg.show_dots !== false && ordered.length > 1) {
        var dots = document.createElement("div");
        dots.className = "od-slider-dots flex items-center justify-center gap-1.5 mt-3";
        dots.setAttribute("data-od-slider-dots", "");
        sec.appendChild(dots);
      }
      sec.hidden = false;
    }));
    initProductSliders();
    if (wishlistCtrl && typeof wishlistCtrl.syncUi === "function") wishlistCtrl.syncUi();
    if (compareCtrl && typeof compareCtrl.syncUi === "function") compareCtrl.syncUi();
    countdownTickFn();
  }
})();

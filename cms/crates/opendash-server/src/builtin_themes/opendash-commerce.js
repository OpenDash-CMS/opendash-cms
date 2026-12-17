(function () {
  if (typeof window === "undefined" || window.__odCommerceBooted) return;
  window.__odCommerceBooted = true;

  var CART_HINT_KEY = "od_cart_active";
  var lastCart = null;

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

  async function apiJson(url, opts) {
    var resp = await fetch(url, Object.assign({
      credentials: "same-origin",
      headers: { "Content-Type": "application/json" }
    }, opts || {}));
    var text = await resp.text();
    var data = null;
    try { data = text ? JSON.parse(text) : null; } catch (_) { data = null; }
    if (!resp.ok) {
      var msg = (data && (data.error || data.message)) || text || ("HTTP " + resp.status);
      var err = new Error(msg);
      err.status = resp.status;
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

    if (!hasNativeCartUi() && readHint() === "1") {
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

  function initBuyBox(box) {
    var jsonEl = box.querySelector(".od-product-variants-json");
    if (!jsonEl) return;
    var payload;
    try { payload = JSON.parse(jsonEl.textContent || "{}"); } catch (_) { return; }
    var variants = Array.isArray(payload.variants) ? payload.variants : [];
    var currency = payload.currency || null;
    if (!variants.length) return;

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

      if (!selectedVariant) {
        if (skuEl) skuEl.textContent = "-";
        if (cmpEl) cmpEl.hidden = true;
        if (discEl) discEl.hidden = true;
        if (stockEl) stockEl.textContent = stockEl.getAttribute("data-unavailable") || lbl("unavailable", "Unavailable");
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
          ? (stockEl.getAttribute("data-in-stock") || "In stock")
          : (stockEl.getAttribute("data-out-of-stock") || "Out of stock");
      }
      if (qtyInput) {
        var maxQty = selectedVariant.track_inventory ? Math.max(1, Number(selectedVariant.available_qty || 1)) : 999;
        qtyInput.max = String(maxQty);
        if (parseInt(qtyInput.value || "1", 10) > maxQty) qtyInput.value = String(maxQty);
      }
      var dis = !selectedVariant.in_stock;
      [addBtn, buyNowBtn, stAddBtn, stBuyNowBtn].forEach(function (b) { if (b) b.disabled = dis; });
      if (userInitiated && selectedVariant.image_url && isSafeUrl(selectedVariant.image_url)) {
        var eid = box.getAttribute("data-entry-id");
        var gal = eid ? document.querySelector('[data-od-product-gallery][data-entry-id="' + eid + '"]') : document.querySelector("[data-od-product-gallery]");
        var mainImg = gal && gal.querySelector("[data-od-gallery-main]");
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
    function syncSummaryTotals() {
      if (!summaryBox) return;
      var shipEl = summaryBox.querySelector("[data-od-summary-shipping]");
      var totalEl = summaryBox.querySelector("[data-od-summary-total]");
      var reqShip = summaryBox.getAttribute("data-requires-shipping") === "1";
      var baseTotal = parseInt(summaryBox.getAttribute("data-base-total") || "0", 10) || 0;
      var checked = ratesWrap ? ratesWrap.querySelector('input[name="shipping_rate_id"]:checked') : null;
      var shipAmt = reqShip && checked ? (parseInt(checked.getAttribute("data-od-rate-amount") || "0", 10) || 0) : 0;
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
        if (msgEl) msgEl.textContent = err.message;
        if (submitBtn) submitBtn.disabled = false;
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
      if (!r.ok) return null;
      return await r.json();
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
          await apiJson("/api/customer/login", {
            method: "POST",
            body: JSON.stringify({ email: String(fd.get("email") || ""), password: String(fd.get("password") || "") })
          });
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
          await apiJson("/api/customer/register", {
            method: "POST",
            body: JSON.stringify({ display_name: String(fd.get("display_name") || ""), email: String(fd.get("email") || ""), password: String(fd.get("password") || "") })
          });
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
            else el.value = value;
          });
        }
      });
      var drawer = form.querySelector("details");
      if (drawer && window.matchMedia("(max-width: 640px)").matches) drawer.open = false;
    });
    document.querySelectorAll("[data-od-active-filters]").forEach(function (nav) {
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
      var buttons = form.querySelectorAll("button[type=submit]");
      var preview = Array.from(buttons).every(function (b) { return b.disabled; });
      var output = form.querySelector("output");
      var pending = false;
      function update(userInitiated) {
        var option = selector && selector.selectedOptions[0];
        var disabled = preview || pending || (selector && (!option || option.disabled));
        buttons.forEach(function (b) { b.disabled = Boolean(disabled); });
        if (!option) return;
        root.querySelectorAll("[data-od-condition]").forEach(function (el) {
          var match = el.dataset.odCondition === "on_sale" ? option.dataset.sale === "true" : !option.disabled;
          el.hidden = match === (el.dataset.negate === "true");
        });
        root.querySelectorAll("[data-od-field-values]").forEach(function (el) {
          el.textContent = JSON.parse(el.dataset.odFieldValues)[option.value] || "";
        });
        ["price", "compare", "sku"].forEach(function (key) {
          root.querySelectorAll("[data-od-card-" + key + "]").forEach(function (el) {
            el.textContent = option.dataset[key] || "";
          });
        });
        root.querySelectorAll("[data-od-card-stock]").forEach(function (el) {
          el.textContent = option.disabled ? el.dataset.off : el.dataset.on;
        });
        if (userInitiated) {
          root.querySelectorAll("[data-od-card-image],[data-od-gallery-main]").forEach(function (img) {
            if (!img.dataset.initialImage) img.dataset.initialImage = img.src;
            img.src = option.dataset.image || img.dataset.initialImage;
          });
        }
      }
      if (selector) selector.addEventListener("change", function () { update(true); });
      update(false);
      form.addEventListener("submit", async function (event) {
        event.preventDefault();
        if (pending || preview || !form.elements.variant_id) return;
        pending = true;
        update(false);
        try {
          var cart = await apiJson("/api/public/commerce/cart/items", {
            method: "POST", body: JSON.stringify({
              variant_id: Number(form.elements.variant_id.value), qty: Number(form.elements.qty.value)
            })
          });
          window.dispatchEvent(new CustomEvent("od:cart-updated", {detail: cart}));
          output.textContent = lbl("added_to_cart", "Added to cart");
        } catch (err) {
          output.textContent = err.message;
        } finally {
          pending = false;
          update(false);
        }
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
  });
})();

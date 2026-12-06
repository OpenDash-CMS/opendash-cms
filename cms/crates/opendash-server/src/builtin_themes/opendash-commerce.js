(function () {
  if (typeof window === "undefined" || window.__odCommerceBooted) return;
  window.__odCommerceBooted = true;

  function genUuid() {
    if (window.crypto && typeof window.crypto.randomUUID === "function") {
      return window.crypto.randomUUID();
    }
    return "od-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 12);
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
    return cur.symbol_position === "before"
      ? neg + cur.symbol + num
      : neg + num + " " + cur.symbol;
  }

  function updateCartWidgets(cart) {
    if (!cart) return;
    document.querySelectorAll("[data-od-cart-badge-count]").forEach(function (el) {
      el.textContent = String(cart.item_count || 0);
    });
    document.querySelectorAll("[data-od-mini-cart]").forEach(function (box) {
      var countEl = box.querySelector("[data-od-mini-count]");
      var totalEl = box.querySelector("[data-od-mini-total]");
      var listEl = box.querySelector("[data-od-mini-items]");
      if (countEl) countEl.textContent = String(cart.item_count || 0);
      if (totalEl) totalEl.textContent = formatMinor(cart.total_minor || 0, cart.currency);
      if (listEl) {
        while (listEl.firstChild) listEl.removeChild(listEl.firstChild);
        var items = Array.isArray(cart.items) ? cart.items : [];
        if (items.length === 0) {
          var emptyLi = document.createElement("li");
          emptyLi.className = "text-sm opacity-70";
          emptyLi.textContent = listEl.getAttribute("data-empty-text") || "Empty cart";
          listEl.appendChild(emptyLi);
        } else {
          items.forEach(function (item) {
            var li = document.createElement("li");
            li.className = "flex items-center justify-between gap-2 text-sm py-1";
            var name = document.createElement("span");
            var variantSuffix = item.variant_title && item.variant_title !== "Default" ? " (" + item.variant_title + ")" : "";
            name.textContent = item.product_title + variantSuffix + " × " + item.qty;
            var amt = document.createElement("span");
            amt.className = "whitespace-nowrap tabular-nums";
            amt.textContent = formatMinor(item.line_total_minor, cart.currency);
            li.appendChild(name);
            li.appendChild(amt);
            listEl.appendChild(li);
          });
        }
      }
    });
  }

  window.addEventListener("od:cart-updated", function (ev) {
    updateCartWidgets(ev.detail);
  });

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

    function syncOptionButtons() {
      box.querySelectorAll("[data-od-opt-idx]").forEach(function (btn) {
        var idx = parseInt(btn.getAttribute("data-od-opt-idx") || "0", 10);
        var val = btn.getAttribute("data-od-opt-val") || "";
        var active = selectedOpts[idx] === val;
        btn.setAttribute("aria-pressed", active ? "true" : "false");
        btn.classList.toggle("od-opt-active", active);
      });
    }

    function applyVariant() {
      var match = variants.find(function (v) {
        return (v.option1 || null) === selectedOpts[0]
          && (v.option2 || null) === selectedOpts[1]
          && (v.option3 || null) === selectedOpts[2];
      });
      if (match) selectedVariant = match;
      syncOptionButtons();
      var priceEl = box.querySelector("[data-od-price]");
      var cmpEl = box.querySelector("[data-od-compare-at]");
      var skuEl = box.querySelector("[data-od-sku]");
      var stockEl = box.querySelector("[data-od-stock]");
      var addBtn = box.querySelector("[data-od-add-to-cart]");
      if (priceEl) priceEl.textContent = selectedVariant.price_formatted || formatMinor(selectedVariant.price_minor, currency);
      if (cmpEl) {
        if (selectedVariant.compare_at_minor) {
          cmpEl.textContent = selectedVariant.compare_at_formatted || formatMinor(selectedVariant.compare_at_minor, currency);
          cmpEl.hidden = false;
        } else {
          cmpEl.hidden = true;
        }
      }
      if (skuEl) skuEl.textContent = selectedVariant.sku || "-";
      if (stockEl) {
        stockEl.textContent = selectedVariant.in_stock
          ? (stockEl.getAttribute("data-in-stock") || "In stock")
          : (stockEl.getAttribute("data-out-of-stock") || "Out of stock");
      }
      if (addBtn) addBtn.disabled = !selectedVariant.in_stock;
      if (selectedVariant.image_url) {
        var eid = box.getAttribute("data-entry-id");
        var gal = eid ? document.querySelector('[data-od-product-gallery][data-entry-id="' + eid + '"]') : document.querySelector("[data-od-product-gallery]");
        var mainImg = gal && gal.querySelector("[data-od-gallery-main]");
        if (mainImg) mainImg.setAttribute("src", selectedVariant.image_url);
      }
    }

    box.addEventListener("click", async function (ev) {
      var optBtn = ev.target.closest("[data-od-opt-idx]");
      if (optBtn) {
        var idx = parseInt(optBtn.getAttribute("data-od-opt-idx") || "0", 10);
        selectedOpts[idx] = optBtn.getAttribute("data-od-opt-val") || null;
        applyVariant();
        return;
      }
      var addBtn = ev.target.closest("[data-od-add-to-cart]");
      if (addBtn) {
        ev.preventDefault();
        var qtyInput = box.querySelector("[data-od-qty]");
        var qty = qtyInput ? Math.max(1, parseInt(qtyInput.value || "1", 10) || 1) : 1;
        var msgEl = box.querySelector("[data-od-buy-msg]");
        addBtn.disabled = true;
        try {
          var cart = await apiJson("/api/public/commerce/cart/items", {
            method: "POST",
            body: JSON.stringify({ variant_id: selectedVariant.id, qty: qty })
          });
          window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
          if (msgEl) msgEl.textContent = addBtn.getAttribute("data-added-text") || "Added to cart";
        } catch (err) {
          if (msgEl) msgEl.textContent = err.message;
        } finally {
          addBtn.disabled = !selectedVariant.in_stock;
        }
      }
    });

    applyVariant();
  }

  function initGalleries() {
    document.querySelectorAll("[data-od-product-gallery]").forEach(function (gal) {
      var mainImg = gal.querySelector("[data-od-gallery-main]");
      gal.addEventListener("click", function (ev) {
        var thumb = ev.target.closest("[data-od-gallery-thumb]");
        if (thumb && mainImg) {
          var src = thumb.getAttribute("data-src");
          if (src) mainImg.setAttribute("src", src);
        }
      });
    });
  }

  function initCartPage() {
    var root = document.querySelector("[data-od-cart-page]");
    if (!root) return;
    root.addEventListener("click", async function (ev) {
      var btn = ev.target.closest("[data-od-cart-action]");
      if (!btn) return;
      var vid = parseInt(btn.getAttribute("data-variant-id") || "0", 10);
      var action = btn.getAttribute("data-od-cart-action");
      var msgEl = root.querySelector("[data-od-cart-msg]");
      try {
        var cart;
        if (action === "remove") {
          cart = await apiJson("/api/public/commerce/cart/items/" + vid, { method: "DELETE" });
        } else {
          var cur = parseInt(btn.getAttribute("data-qty") || "1", 10);
          var nextQty = action === "inc" ? cur + 1 : Math.max(0, cur - 1);
          cart = await apiJson("/api/public/commerce/cart/items/" + vid, {
            method: nextQty === 0 ? "DELETE" : "PATCH",
            body: nextQty === 0 ? undefined : JSON.stringify({ qty: nextQty })
          });
        }
        window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
        window.location.reload();
      } catch (err) {
        if (msgEl) msgEl.textContent = err.message;
      }
    });

    var couponForm = root.querySelector("[data-od-coupon-form]");
    if (couponForm) {
      couponForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        var msgEl = root.querySelector("[data-od-cart-msg]");
        var code = (couponForm.querySelector('[name="code"]') || {}).value || "";
        try {
          var cart = await apiJson("/api/public/commerce/cart/coupon", {
            method: "POST",
            body: JSON.stringify({ code: code.trim() || null })
          });
          window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
          window.location.reload();
        } catch (err) {
          if (msgEl) msgEl.textContent = err.message;
        }
      });
    }
    var clearBtn = root.querySelector("[data-od-coupon-clear]");
    if (clearBtn) {
      clearBtn.addEventListener("click", async function () {
        var cart = await apiJson("/api/public/commerce/cart/coupon", {
          method: "POST",
          body: JSON.stringify({ code: null })
        });
        window.dispatchEvent(new CustomEvent("od:cart-updated", { detail: cart }));
        window.location.reload();
      });
    }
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
    if (countrySel && ratesWrap) {
      countrySel.addEventListener("change", async function () {
        try {
          var quote = await apiJson("/api/public/commerce/shipping-quote", {
            method: "POST",
            body: JSON.stringify({ country_code: countrySel.value })
          });
          while (ratesWrap.firstChild) ratesWrap.removeChild(ratesWrap.firstChild);
          (quote.rates || []).forEach(function (r, idx) {
            var lbl = document.createElement("label");
            lbl.className = "flex items-center justify-between gap-3 rounded border border-od-border px-3 py-2";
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
            lbl.appendChild(left);
            lbl.appendChild(fee);
            ratesWrap.appendChild(lbl);
          });
          syncSummaryTotals();
        } catch (err) {
          if (msgEl) msgEl.textContent = err.message;
        }
      });
    }

    form.addEventListener("submit", async function (ev) {
      ev.preventDefault();
      var submitBtn = form.querySelector('[type="submit"]');
      if (submitBtn) submitBtn.disabled = true;
      if (msgEl) msgEl.textContent = "";
      try {
        var fd = new FormData(form);
        var checkoutToken = null;
        try {
          var resv = await apiJson("/api/public/commerce/checkout/reserve", {
            method: "POST",
            body: JSON.stringify({})
          });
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
          customer_note: String(fd.get("customer_note") || "") || null
        };
        var out = await apiJson("/api/public/commerce/checkout", {
          method: "POST",
          body: JSON.stringify(body)
        });
        if (out && typeof out.redirect_url === "string") {
          var target = out.redirect_url;
          var safeRedirect = target === target.trim()
            && !/[\u0000-\u001f\u007f\\]/.test(target)
            && (/^https:\/\//i.test(target) || /^\/(?![/\\])/.test(target));
          window.location.assign(safeRedirect ? target : ("/order-received?order=" + encodeURIComponent(out.order_number || "")));
        }
      } catch (err) {
        if (msgEl) msgEl.textContent = err.message;
        if (submitBtn) submitBtn.disabled = false;
      }
    });
  }

  function initOrderLookupPage() {
    var form = document.querySelector("[data-od-lookup-form]");
    if (!form) return;
    var outBox = document.querySelector("[data-od-lookup-result]");
    form.addEventListener("submit", async function (ev) {
      ev.preventDefault();
      var fd = new FormData(form);
      if (outBox) outBox.textContent = "";
      try {
        var res = await apiJson("/api/public/commerce/orders/lookup", {
          method: "POST",
          body: JSON.stringify({
            order_number: String(fd.get("order_number") || ""),
            customer_phone: String(fd.get("customer_phone") || "") || null,
            lookup_token: String(fd.get("lookup_token") || "") || null
          })
        });
        if (outBox && res) {
          while (outBox.firstChild) outBox.removeChild(outBox.firstChild);
          var card = document.createElement("div");
          card.className = "border rounded-lg p-4 space-y-2 mt-4";
          var h = document.createElement("h2");
          h.className = "font-semibold text-lg";
          h.textContent = res.order_number + " — " + (res.fulfillment_status_label || res.fulfillment_status) + " / " + (res.payment_status_label || res.payment_status);
          var p1 = document.createElement("p");
          p1.textContent = res.customer_name + " (" + res.customer_phone + ")";
          var p2 = document.createElement("p");
          p2.textContent = formatMinor(res.total_minor, res.currency);
          card.appendChild(h);
          card.appendChild(p1);
          card.appendChild(p2);
          outBox.appendChild(card);
        }
      } catch (err) {
        if (outBox) outBox.textContent = err.message;
      }
    });
  }

  async function getCustomerMe() {
    try {
      var r = await fetch("/api/customer/me", { credentials: "same-origin", cache: "no-store" });
      if (!r.ok) return null;
      return await r.json();
    } catch (_) { return null; }
  }

  function initDownloadButtons() {
    document.addEventListener("click", async function (ev) {
      var btn = ev.target.closest("[data-od-download-grant]");
      if (!btn) return;
      ev.preventDefault();
      var gid = btn.getAttribute("data-od-download-grant");
      var msgEl = (btn.closest("section") || document).querySelector("[data-od-download-msg]");
      btn.disabled = true;
      try {
        var me = await getCustomerMe();
        var hdrs = { "Content-Type": "application/json", "Accept": "application/json" };
        if (me && me.csrf_token) hdrs["x-customer-csrf"] = me.csrf_token;
        var resp = await fetch("/api/public/commerce/downloads/" + encodeURIComponent(gid), {
          method: "POST",
          credentials: "same-origin",
          headers: hdrs,
          body: JSON.stringify({})
        });
        var ct = (resp.headers.get("content-type") || "").toLowerCase();
        if (!resp.ok) {
          var errTxt = await resp.text();
          var errMsg = errTxt || ("HTTP " + resp.status);
          try {
            var parsedErr = JSON.parse(errTxt);
            if (parsedErr && parsedErr.error) errMsg = parsedErr.error;
          } catch (_) {}
          throw new Error(errMsg);
        }
        if (ct.indexOf("application/json") !== -1) {
          var data = await resp.json();
          if (data && data.url) window.location.assign(data.url);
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
        if (msgEl) msgEl.textContent = btn.getAttribute("data-downloaded-text") || "Đã bắt đầu tải tệp xuống.";
      } catch (err) {
        if (msgEl) msgEl.textContent = err.message;
      } finally {
        btn.disabled = false;
      }
    });
  }

  function initAccountPages() {
    var root = document.querySelector("[data-od-account-page]");
    if (!root) return;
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
            body: JSON.stringify({
              display_name: String(fd.get("display_name") || ""),
              email: String(fd.get("email") || ""),
              password: String(fd.get("password") || "")
            })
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
        await fetch("/api/customer/logout", {
          method: "POST",
          credentials: "same-origin",
          headers: { "x-customer-csrf": me.csrf_token }
        });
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
    async function mutateAddresses(transformFn, msgEl) {
      var me = await getCustomerMe();
      if (!me || !me.csrf_token) throw new Error("Not signed in");
      var cur = await apiJson("/api/public/commerce/account/addresses", { method: "GET" });
      var nextList = transformFn(Array.isArray(cur && cur.addresses) ? cur.addresses : []);
      await apiJson("/api/public/commerce/account/addresses", {
        method: "PUT",
        headers: { "Content-Type": "application/json", "x-customer-csrf": me.csrf_token },
        body: JSON.stringify({ addresses: nextList })
      });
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
            var base = list.map(function (a) {
              return { id: a.id, label: a.label, is_default: isDef ? false : Boolean(a.is_default), address: a.address };
            });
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
          }, msg);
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
          await mutateAddresses(function (list) {
            return list.filter(function (a) { return a.id !== delId; });
          }, msg);
        } else if (defBtn) {
          var defId = defBtn.getAttribute("data-od-addr-default");
          await mutateAddresses(function (list) {
            return list.map(function (a) {
              return { id: a.id, label: a.label, is_default: a.id === defId, address: a.address };
            });
          }, msg);
        }
      } catch (err) { if (msg) msg.textContent = err.message; }
    });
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
        btn.textContent = btn.getAttribute("data-copied-label") || "Đã chép!";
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
    left.className = "flex items-center gap-2";
    var stars = document.createElement("span");
    stars.className = "font-semibold";
    var rating = Math.max(1, Math.min(5, Number(rv.rating || 5)));
    var starText = "";
    for (var i = 0; i < 5; i++) starText += i < rating ? "\u2605" : "\u2606";
    stars.textContent = starText;
    var author = document.createElement("span");
    author.className = "font-medium";
    author.textContent = rv.author_name || "";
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
              "/api/public/commerce/products/" + encodeURIComponent(entryId) +
                "/reviews?limit=" + encodeURIComponent(limit) +
                "&offset=" + encodeURIComponent(offset),
              { method: "GET" }
            );
            var items = Array.isArray(res && res.items) ? res.items : [];
            items.forEach(function (rv) {
              listEl.appendChild(buildReviewCard(rv, verifiedLabel, replyLabel));
            });
            var nextOffset = offset + items.length;
            moreBtn.setAttribute("data-offset", String(nextOffset));
            if (items.length === 0 || nextOffset >= Number(res && res.total || 0)) {
              moreBtn.hidden = true;
            }
          } catch (_) {
          } finally {
            moreBtn.disabled = false;
          }
        });
      }
      var form = root.querySelector("[data-od-review-form]");
      if (form) {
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
            var res = await apiJson(
              "/api/public/commerce/products/" + encodeURIComponent(entryId) + "/reviews",
              { method: "POST", headers: hdrs, body: JSON.stringify(payload) }
            );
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

  document.addEventListener("DOMContentLoaded", function () {
    document.querySelectorAll("[data-od-buy-box]").forEach(initBuyBox);
    initGalleries();
    initCartPage();
    initCheckoutPage();
    initOrderLookupPage();
    initAccountPages();
    initDownloadButtons();
    initCopyButtons();
    initProductReviews();
  });
})();

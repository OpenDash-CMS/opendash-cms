use std::sync::atomic::Ordering;

use minijinja::{
    Value,
    value::{Kwargs, ValueKind, from_args},
};
use opendash_core::commerce::format_money;

use super::{args::mj_err, bridge::TemplateQueryBridge};
use crate::{
    storage::commerce::{
        ProductCatalogQuery, get_public_product_by_slug_or_id, load_cart_view_by_token_hash,
        load_public_reviews_for_render_in_conn, query_public_products,
    },
    template_sec::json_to_safe_value,
};

fn map_opt_str(map: Option<&Value>, key: &str) -> Option<String> {
    map?.get_attr(key)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|s| !s.trim().is_empty())
}

fn map_opt_i64(map: Option<&Value>, key: &str) -> Option<i64> {
    map?.get_attr(key).ok().and_then(|v| v.as_i64())
}

impl TemplateQueryBridge {
    pub(super) fn handle_od_products(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        let pos_map = (pos.len() == 1 && pos[0].kind() == ValueKind::Map).then_some(&pos[0]);
        if pos.len() > 1 || (pos.len() == 1 && pos_map.is_none()) {
            return Err(mj_err("od_products: expected optional options map."));
        }
        let query = ProductCatalogQuery {
            locale: Some(self.locale.clone()),
            category: kwargs
                .get::<Option<String>>("category")?
                .or_else(|| map_opt_str(pos_map, "category")),
            tag: kwargs
                .get::<Option<String>>("tag")?
                .or_else(|| map_opt_str(pos_map, "tag")),
            q: kwargs
                .get::<Option<String>>("q")?
                .or_else(|| map_opt_str(pos_map, "q")),
            min_price: kwargs
                .get::<Option<i64>>("min_price")?
                .or_else(|| map_opt_i64(pos_map, "min_price")),
            max_price: kwargs
                .get::<Option<i64>>("max_price")?
                .or_else(|| map_opt_i64(pos_map, "max_price")),
            sort: kwargs
                .get::<Option<String>>("sort")?
                .or_else(|| map_opt_str(pos_map, "sort")),
            in_stock: kwargs.get::<Option<bool>>("in_stock")?.or_else(|| {
                pos_map
                    .and_then(|m| m.get_attr("in_stock").ok())
                    .and_then(|v| {
                        if v.is_undefined() || v.is_none() {
                            None
                        } else {
                            Some(v.is_true())
                        }
                    })
            }),
            page: kwargs
                .get::<Option<i64>>("page")?
                .or_else(|| map_opt_i64(pos_map, "page")),
            limit: kwargs
                .get::<Option<i64>>("limit")?
                .or_else(|| map_opt_i64(pos_map, "limit")),
        };
        kwargs.assert_all_used()?;
        let cache_key = format!(
            "c_prods:{}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}",
            self.locale,
            query.category,
            query.tag,
            query.q,
            query.min_price,
            query.max_price,
            query.sort,
            query.in_stock,
            query.page,
            query.limit
        );
        self.cached_or_query(&cache_key, || {
            let db = self.db.clone();
            let page = self.run_async_read(async move {
                query_public_products(&db, &query)
                    .await
                    .map_err(|e| e.1.to_string())
            })?;
            let json = serde_json::to_value(&page.items).map_err(|e| mj_err(e.to_string()))?;
            Ok(json_to_safe_value(&json))
        })
    }

    pub(super) fn handle_od_product(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        let kw_id = kwargs.get::<Option<i64>>("id")?;
        let kw_slug = kwargs.get::<Option<String>>("slug")?;
        kwargs.assert_all_used()?;

        let (entry_id, slug) = if kw_id.is_some() || kw_slug.is_some() {
            (kw_id, kw_slug)
        } else if pos.len() == 1 {
            if let Some(id) = pos[0].as_i64() {
                (Some(id), None)
            } else if let Some(s) = pos[0].as_str() {
                (None, Some(s.to_owned()))
            } else {
                return Err(mj_err("od_product: expected entry id or slug."));
            }
        } else {
            return Err(mj_err("od_product: expected 1 argument (id or slug)."));
        };

        let cache_key = format!("c_prod:{}:{entry_id:?}:{slug:?}", self.locale);
        self.cached_or_query(&cache_key, || {
            let db = self.db.clone();
            let locale = self.locale.clone();
            let found = self.run_async_read(async move {
                let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
                get_public_product_by_slug_or_id(&mut conn, &locale, entry_id, slug.as_deref())
                    .await
                    .map_err(|e| e.1.to_string())
            })?;
            match found {
                Some(p) => {
                    let json = serde_json::to_value(&p).map_err(|e| mj_err(e.to_string()))?;
                    Ok(json_to_safe_value(&json))
                }
                None => Ok(Value::UNDEFINED),
            }
        })
    }

    pub(super) fn load_commerce_cart_json_inner(
        &self,
    ) -> Result<serde_json::Value, minijinja::Error> {
        let Some(token_hash) = self.cart_token_hash.clone() else {
            return Ok(serde_json::json!({
                "items": [],
                "coupon_code": null,
                "subtotal_minor": 0,
                "discount_minor": 0,
                "shipping_minor": 0,
                "tax_minor": 0,
                "total_minor": 0,
                "total_weight_grams": 0,
                "requires_shipping": false,
                "item_count": 0
            }));
        };
        if let Some(ref used) = self.cart_used {
            used.store(true, Ordering::Relaxed);
        }

        let db = self.db.clone();
        self.run_async_read(async move {
            let enabled = crate::storage::settings::is_commerce_enabled(&db)
                .await
                .unwrap_or(false);
            if !enabled {
                return Ok(serde_json::json!({
                    "items": [],
                    "coupon_code": null,
                    "subtotal_minor": 0,
                    "discount_minor": 0,
                    "shipping_minor": 0,
                    "tax_minor": 0,
                    "total_minor": 0,
                    "total_weight_grams": 0,
                    "requires_shipping": false,
                    "item_count": 0
                }));
            }
            let view = load_cart_view_by_token_hash(&db, Some(&token_hash), None, None)
                .await
                .map_err(|e| e.1.to_string())?;
            serde_json::to_value(view).map_err(|e| e.to_string())
        })
    }

    pub(super) fn handle_od_cart(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        if !pos.is_empty() {
            return Err(mj_err("od_cart: takes no positional arguments."));
        }
        kwargs.assert_all_used()?;
        let val = self.load_commerce_cart_json_inner()?;
        Ok(json_to_safe_value(&val))
    }

    pub(super) fn handle_od_money(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        let kw_amount = kwargs.get::<Option<i64>>("amount")?;
        kwargs.assert_all_used()?;
        let amount = if let Some(a) = kw_amount {
            a
        } else if pos.len() == 1 {
            pos[0]
                .as_i64()
                .ok_or_else(|| mj_err("od_money: minor unit amount must be an integer."))?
        } else {
            return Err(mj_err("od_money: expected integer minor unit amount."));
        };
        let cfg_val = self.cached_or_query("c_currency_cfg", || {
            let db = self.db.clone();
            let cfg = self.run_async_read(async move {
                let (settings, _) = crate::storage::settings::get_commerce_settings(&db)
                    .await
                    .map_err(|e| e.1.to_string())?;
                serde_json::to_value(settings.currency).map_err(|e| e.to_string())
            })?;
            Ok(json_to_safe_value(&cfg))
        })?;
        let def = opendash_core::commerce::CurrencyConfig::default();
        let sym_pos = match cfg_val
            .get_attr("symbol_position")
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .as_deref()
        {
            Some("before") => opendash_core::commerce::SymbolPosition::Before,
            _ => opendash_core::commerce::SymbolPosition::After,
        };
        let currency = opendash_core::commerce::CurrencyConfig {
            code: map_opt_str(Some(&cfg_val), "code").unwrap_or(def.code),
            symbol: map_opt_str(Some(&cfg_val), "symbol").unwrap_or(def.symbol),
            decimal_digits: map_opt_i64(Some(&cfg_val), "decimal_digits")
                .map(|n| n.clamp(0, 4) as u8)
                .unwrap_or(def.decimal_digits),
            decimal_sep: map_opt_str(Some(&cfg_val), "decimal_sep").unwrap_or(def.decimal_sep),
            thousand_sep: map_opt_str(Some(&cfg_val), "thousand_sep").unwrap_or(def.thousand_sep),
            symbol_position: sym_pos,
        };
        Ok(Value::from(format_money(amount, &currency)))
    }

    pub(super) fn handle_od_product_reviews(
        &self,
        raw: &[Value],
    ) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        let kw_id = kwargs.get::<Option<i64>>("entry_id")?;
        let kw_limit = kwargs.get::<Option<i64>>("limit")?;
        kwargs.assert_all_used()?;
        let entry_id = if let Some(id) = kw_id {
            if !pos.is_empty() {
                return Err(mj_err(
                    "od_product_reviews: cannot mix positional and keyword entry_id.",
                ));
            }
            id
        } else if !pos.is_empty() && pos.len() <= 2 {
            pos[0]
                .as_i64()
                .ok_or_else(|| mj_err("od_product_reviews: expected integer entry_id."))?
        } else {
            return Err(mj_err(
                "od_product_reviews: expected entry_id and optional limit.",
            ));
        };
        let limit = match (kw_limit, pos.get(1)) {
            (Some(l), _) => l.clamp(1, 20),
            (None, Some(v)) => v
                .as_i64()
                .ok_or_else(|| mj_err("od_product_reviews: expected integer limit."))?
                .clamp(1, 20),
            (None, None) => 10,
        };
        let cache_key = format!("c_reviews:{entry_id}:{limit}");
        self.cached_or_query(&cache_key, || {
            let db = self.db.clone();
            let found = self.run_async_read(async move {
                let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
                load_public_reviews_for_render_in_conn(&mut conn, entry_id, limit, 0)
                    .await
                    .map_err(|e| e.1.to_string())
            })?;
            match found {
                Some(page) => {
                    let json = serde_json::to_value(&page).map_err(|e| mj_err(e.to_string()))?;
                    Ok(json_to_safe_value(&json))
                }
                None => Ok(Value::UNDEFINED),
            }
        })
    }
}

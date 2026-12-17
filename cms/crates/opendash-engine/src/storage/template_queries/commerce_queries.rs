use std::sync::atomic::Ordering;

use minijinja::{
    Value,
    value::{Kwargs, ValueKind, from_args},
};
use opendash_core::commerce::format_money;

use super::{
    args::mj_err,
    bridge::TemplateQueryBridge,
    hydration_args::{extract_hydrated_id_list, map_bool, map_i64, map_opt_str, map_val},
};
use crate::{
    storage::commerce::{
        ProductCatalogQuery, get_public_product_by_slug_or_id, load_cart_view_by_token_hash,
        load_public_reviews_for_render_in_conn, query_public_products,
    },
    template_sec::json_to_safe_value,
};

impl TemplateQueryBridge {
    pub(super) fn handle_od_products(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        let pos_map = (pos.len() == 1 && pos[0].kind() == ValueKind::Map).then(|| &pos[0]);
        if pos.len() > 1 || (pos.len() == 1 && pos_map.is_none()) {
            return Err(mj_err("od_products: expected optional options map."));
        }
        let kw_query_mode = kwargs.get::<Option<String>>("query_mode")?;
        let kw_include_ids = kwargs.get::<Option<Value>>("include_ids")?;
        let kw_category = kwargs.get::<Option<String>>("category")?;
        let kw_tag = kwargs.get::<Option<String>>("tag")?;
        let kw_category_ids = kwargs.get::<Option<Value>>("category_ids")?;
        let kw_tag_ids = kwargs.get::<Option<Value>>("tag_ids")?;
        let kw_exclude_ids = kwargs.get::<Option<Value>>("exclude_ids")?;
        let kw_exclude_current = kwargs.get::<Option<bool>>("exclude_current")?;
        let kw_q = kwargs.get::<Option<String>>("q")?;
        let kw_min_price = kwargs.get::<Option<i64>>("min_price")?;
        let kw_max_price = kwargs.get::<Option<i64>>("max_price")?;
        let kw_sort = kwargs.get::<Option<String>>("sort")?;
        let kw_in_stock = kwargs.get::<Option<bool>>("in_stock")?;
        let kw_in_stock_only = kwargs.get::<Option<bool>>("in_stock_only")?;
        let kw_on_sale = kwargs.get::<Option<bool>>("on_sale")?;
        let kw_on_sale_only = kwargs.get::<Option<bool>>("on_sale_only")?;
        let kw_offset = kwargs.get::<Option<i64>>("offset")?;
        let kw_page = kwargs.get::<Option<i64>>("page")?;
        let kw_limit = kwargs.get::<Option<i64>>("limit")?;
        kwargs.assert_all_used()?;

        let query_mode = kw_query_mode.or_else(|| map_opt_str(pos_map, "query_mode"));
        let manual_mode = match query_mode.as_deref().map(str::trim) {
            None | Some("dynamic") => false,
            Some("manual") => true,
            Some(other) => {
                return Err(mj_err(format!(
                    "od_products: unsupported query_mode '{other}'."
                )));
            }
        };

        let allow_map_include_ids = manual_mode || query_mode.is_none();
        let include_ids_val = kw_include_ids.or_else(|| {
            allow_map_include_ids
                .then(|| map_val(pos_map, "include_ids"))
                .flatten()
        });
        let mut include_ids =
            extract_hydrated_id_list(include_ids_val.as_ref(), "include_ids", "od_products")?;
        if manual_mode && include_ids.is_none() {
            include_ids = Some(Vec::new());
        }

        let category_ids_val = kw_category_ids.or_else(|| {
            (!manual_mode)
                .then(|| map_val(pos_map, "category_ids"))
                .flatten()
        });
        let category_ids =
            extract_hydrated_id_list(category_ids_val.as_ref(), "category_ids", "od_products")?;

        let tag_ids_val = kw_tag_ids.or_else(|| {
            (!manual_mode)
                .then(|| map_val(pos_map, "tag_ids"))
                .flatten()
        });
        let tag_ids = extract_hydrated_id_list(tag_ids_val.as_ref(), "tag_ids", "od_products")?;

        let exclude_ids_val = kw_exclude_ids.or_else(|| {
            (!manual_mode)
                .then(|| map_val(pos_map, "exclude_ids"))
                .flatten()
        });
        let mut exclude_ids =
            extract_hydrated_id_list(exclude_ids_val.as_ref(), "exclude_ids", "od_products")?;
        let exclude_current = kw_exclude_current
            .or_else(|| {
                (!manual_mode)
                    .then(|| map_bool(pos_map, "exclude_current"))
                    .flatten()
            })
            .unwrap_or(false);
        if exclude_current && let Some(cur_id) = self.current_entry_id {
            let list = exclude_ids.get_or_insert_with(Vec::new);
            if !list.contains(&cur_id) {
                list.push(cur_id);
            }
        }

        let in_stock = kw_in_stock
            .or_else(|| {
                (!manual_mode)
                    .then(|| map_bool(pos_map, "in_stock"))
                    .flatten()
            })
            .or_else(|| {
                kw_in_stock_only
                    .or_else(|| {
                        (!manual_mode)
                            .then(|| map_bool(pos_map, "in_stock_only"))
                            .flatten()
                    })
                    .filter(|flag| *flag)
            });

        let on_sale = kw_on_sale
            .or_else(|| {
                (!manual_mode)
                    .then(|| map_bool(pos_map, "on_sale"))
                    .flatten()
            })
            .or_else(|| {
                kw_on_sale_only
                    .or_else(|| {
                        (!manual_mode)
                            .then(|| map_bool(pos_map, "on_sale_only"))
                            .flatten()
                    })
                    .filter(|flag| *flag)
            });

        let query = ProductCatalogQuery {
            selection: Default::default(),
            locale: Some(self.locale.clone()),
            category: kw_category.or_else(|| {
                (!manual_mode)
                    .then(|| map_opt_str(pos_map, "category"))
                    .flatten()
            }),
            tag: kw_tag.or_else(|| {
                (!manual_mode)
                    .then(|| map_opt_str(pos_map, "tag"))
                    .flatten()
            }),
            q: kw_q.or_else(|| (!manual_mode).then(|| map_opt_str(pos_map, "q")).flatten()),
            min_price: kw_min_price.or_else(|| {
                (!manual_mode)
                    .then(|| map_i64(pos_map, "min_price"))
                    .flatten()
            }),
            max_price: kw_max_price.or_else(|| {
                (!manual_mode)
                    .then(|| map_i64(pos_map, "max_price"))
                    .flatten()
            }),
            sort: kw_sort.or_else(|| {
                (!manual_mode)
                    .then(|| map_opt_str(pos_map, "sort"))
                    .flatten()
            }),
            in_stock,
            page: kw_page.or_else(|| map_i64(pos_map, "page")),
            limit: if manual_mode {
                kw_limit.or(Some(24))
            } else {
                kw_limit.or_else(|| map_i64(pos_map, "limit"))
            },
            query_mode,
            include_ids,
            category_ids,
            tag_ids,
            exclude_ids,
            on_sale,
            flash_sale_only: None,
            offset: kw_offset
                .or_else(|| (!manual_mode).then(|| map_i64(pos_map, "offset")).flatten()),
        };
        let current_tag = exclude_current.then_some(self.current_entry_id).flatten();
        let cache_key = format!(
            "c_prods:{}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}",
            self.locale,
            query.category,
            query.tag,
            query.q,
            query.min_price,
            query.max_price,
            query.sort,
            query.in_stock,
            query.page,
            query.limit,
            query.query_mode,
            query.include_ids,
            query.category_ids,
            query.tag_ids,
            query.exclude_ids,
            query.on_sale,
            query.offset,
            current_tag,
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
            decimal_digits: map_i64(Some(&cfg_val), "decimal_digits")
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

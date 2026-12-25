use std::{
    collections::BTreeMap,
    future::Future,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use minijinja::{
    Environment, Value,
    value::{Kwargs, Rest, ValueOrKwargs, from_args},
};
use opendash_core::runtime_policies::UnfilteredHtmlPolicy;
use sqlx::SqlitePool;

use super::{
    args::{
        mj_err, parse_entry_lookup_spec, parse_query_entries_spec, parse_query_page_spec,
        parse_terms_query_spec,
    },
    queries::{fetch_single_entry_view, query_entry_views},
    query_page::query_entry_views_page,
    taxonomy_menu_queries::{fetch_terms_view, resolve_menu_by_key},
};
use crate::{
    storage::menu::MenuViewModel,
    template_sec::{RichTextNonceTable, TemplateQueryExecutor, json_to_safe_value},
};

pub const MAX_TEMPLATE_QUERIES_PER_REQUEST: usize = 64;

pub fn strip_private_option_keys(
    map: &BTreeMap<String, serde_json::Value>,
) -> BTreeMap<String, serde_json::Value> {
    map.iter()
        .filter(|(k, _)| !k.starts_with('_'))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

#[derive(Clone)]
pub struct PublicMenuFilterCtx {
    pub hooks: Arc<crate::hooks::HookDispatcher>,
    pub render_cache: Arc<crate::cache::ExtensionRenderCache>,
    pub origin_host: String,
    pub bypass_cache: bool,
}

impl PublicMenuFilterCtx {
    pub async fn apply(
        &self,
        menus: &mut BTreeMap<String, MenuViewModel>,
        locale: &str,
        current_path: Option<&str>,
        is_customer_logged_in: bool,
    ) {
        self.hooks
            .filter_public_menu_map(
                menus,
                locale,
                current_path,
                is_customer_logged_in,
                &self.origin_host,
                &self.render_cache,
                self.bypass_cache,
            )
            .await;
    }

    pub async fn apply_json_map(
        &self,
        menus: &mut BTreeMap<String, serde_json::Value>,
        locale: &str,
        current_path: Option<&str>,
        is_customer_logged_in: bool,
    ) {
        self.hooks
            .filter_public_menu_json_map(
                menus,
                locale,
                current_path,
                is_customer_logged_in,
                &self.origin_host,
                &self.render_cache,
                self.bypass_cache,
            )
            .await;
    }
}

pub struct TemplateQueryBridge {
    pub db: SqlitePool,
    pub locale: String,
    pub is_preview: bool,
    pub active_theme_id: Option<String>,
    pub current_path: Option<String>,
    pub menus: Arc<BTreeMap<String, MenuViewModel>>,
    pub theme_options: Arc<BTreeMap<String, serde_json::Value>>,
    pub site_options: Arc<BTreeMap<String, serde_json::Value>>,
    pub unfiltered_html_policy: UnfilteredHtmlPolicy,
    pub current_customer: Option<crate::storage::customers::CustomerView>,
    pub cart_token_hash: Option<String>,
    pub cart_used: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub current_entry_id: Option<i64>,
    pub menu_filter: Option<PublicMenuFilterCtx>,
    query_count: AtomicUsize,
    cache: Mutex<BTreeMap<String, Value>>,
    local_richtext_nonces: Mutex<RichTextNonceTable>,
}

impl TemplateQueryBridge {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: SqlitePool,
        locale: impl Into<String>,
        is_preview: bool,
        active_theme_id: Option<String>,
        current_path: Option<String>,
        menus: &BTreeMap<String, MenuViewModel>,
        theme_options: &BTreeMap<String, serde_json::Value>,
        site_options: &BTreeMap<String, serde_json::Value>,
        unfiltered_html_policy: UnfilteredHtmlPolicy,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            locale: locale.into(),
            is_preview,
            active_theme_id,
            current_path,
            menus: Arc::new(menus.clone()),
            theme_options: Arc::new(strip_private_option_keys(theme_options)),
            site_options: Arc::new(strip_private_option_keys(site_options)),
            unfiltered_html_policy,
            current_customer: None,
            cart_token_hash: None,
            cart_used: None,
            current_entry_id: None,
            menu_filter: None,
            query_count: AtomicUsize::new(0),
            cache: Mutex::new(BTreeMap::new()),
            local_richtext_nonces: Mutex::new(RichTextNonceTable::default()),
        })
    }

    pub fn with_commerce_cart(
        mut self: Arc<Self>,
        cart_token_hash: Option<String>,
        cart_used: Arc<std::sync::atomic::AtomicBool>,
    ) -> Arc<Self> {
        if let Some(inner) = Arc::get_mut(&mut self) {
            inner.cart_token_hash = cart_token_hash;
            inner.cart_used = Some(cart_used);
            return self;
        }
        Arc::new(Self {
            db: self.db.clone(),
            locale: self.locale.clone(),
            is_preview: self.is_preview,
            active_theme_id: self.active_theme_id.clone(),
            current_path: self.current_path.clone(),
            menus: Arc::clone(&self.menus),
            theme_options: Arc::clone(&self.theme_options),
            site_options: Arc::clone(&self.site_options),
            unfiltered_html_policy: self.unfiltered_html_policy,
            current_customer: self.current_customer.clone(),
            cart_token_hash,
            cart_used: Some(cart_used),
            current_entry_id: self.current_entry_id,
            menu_filter: self.menu_filter.clone(),
            query_count: AtomicUsize::new(self.query_count.load(Ordering::Relaxed)),
            cache: Mutex::new(BTreeMap::new()),
            local_richtext_nonces: Mutex::new(RichTextNonceTable::default()),
        })
    }

    pub fn with_customer(
        mut self: Arc<Self>,
        customer: Option<crate::storage::customers::CustomerView>,
    ) -> Arc<Self> {
        if let Some(inner) = Arc::get_mut(&mut self) {
            inner.current_customer = customer;
            return self;
        }
        Arc::new(Self {
            db: self.db.clone(),
            locale: self.locale.clone(),
            is_preview: self.is_preview,
            active_theme_id: self.active_theme_id.clone(),
            current_path: self.current_path.clone(),
            menus: Arc::clone(&self.menus),
            theme_options: Arc::clone(&self.theme_options),
            site_options: Arc::clone(&self.site_options),
            unfiltered_html_policy: self.unfiltered_html_policy,
            current_customer: customer,
            cart_token_hash: self.cart_token_hash.clone(),
            cart_used: self.cart_used.clone(),
            current_entry_id: self.current_entry_id,
            menu_filter: self.menu_filter.clone(),
            query_count: AtomicUsize::new(self.query_count.load(Ordering::Relaxed)),
            cache: Mutex::new(BTreeMap::new()),
            local_richtext_nonces: Mutex::new(RichTextNonceTable::default()),
        })
    }

    pub fn with_current_entry_id(mut self: Arc<Self>, current_entry_id: Option<i64>) -> Arc<Self> {
        if let Some(inner) = Arc::get_mut(&mut self) {
            inner.current_entry_id = current_entry_id;
            return self;
        }
        Arc::new(Self {
            db: self.db.clone(),
            locale: self.locale.clone(),
            is_preview: self.is_preview,
            active_theme_id: self.active_theme_id.clone(),
            current_path: self.current_path.clone(),
            menus: Arc::clone(&self.menus),
            theme_options: Arc::clone(&self.theme_options),
            site_options: Arc::clone(&self.site_options),
            unfiltered_html_policy: self.unfiltered_html_policy,
            current_customer: self.current_customer.clone(),
            cart_token_hash: self.cart_token_hash.clone(),
            cart_used: self.cart_used.clone(),
            current_entry_id,
            menu_filter: self.menu_filter.clone(),
            query_count: AtomicUsize::new(self.query_count.load(Ordering::Relaxed)),
            cache: Mutex::new(BTreeMap::new()),
            local_richtext_nonces: Mutex::new(RichTextNonceTable::default()),
        })
    }

    pub fn with_menu_filter(
        mut self: Arc<Self>,
        menu_filter: Option<PublicMenuFilterCtx>,
    ) -> Arc<Self> {
        if let Some(inner) = Arc::get_mut(&mut self) {
            inner.menu_filter = menu_filter;
            return self;
        }
        Arc::new(Self {
            db: self.db.clone(),
            locale: self.locale.clone(),
            is_preview: self.is_preview,
            active_theme_id: self.active_theme_id.clone(),
            current_path: self.current_path.clone(),
            menus: Arc::clone(&self.menus),
            theme_options: Arc::clone(&self.theme_options),
            site_options: Arc::clone(&self.site_options),
            unfiltered_html_policy: self.unfiltered_html_policy,
            current_customer: self.current_customer.clone(),
            cart_token_hash: self.cart_token_hash.clone(),
            cart_used: self.cart_used.clone(),
            current_entry_id: self.current_entry_id,
            menu_filter,
            query_count: AtomicUsize::new(self.query_count.load(Ordering::Relaxed)),
            cache: Mutex::new(BTreeMap::new()),
            local_richtext_nonces: Mutex::new(RichTextNonceTable::default()),
        })
    }

    pub(super) fn run_async_read<F, T>(&self, fut: F) -> Result<T, minijinja::Error>
    where
        F: Future<Output = Result<T, String>> + Send,
        T: Send,
    {
        let res = match tokio::runtime::Handle::try_current() {
            Ok(handle)
                if matches!(
                    handle.runtime_flavor(),
                    tokio::runtime::RuntimeFlavor::MultiThread
                ) =>
            {
                tokio::task::block_in_place(|| handle.block_on(fut))
            }
            _ => std::thread::scope(|s| {
                s.spawn(|| -> Result<T, String> {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| format!("Failed to build template query runtime: {e}"))?;
                    rt.block_on(fut)
                })
                .join()
                .map_err(|_| "Template query worker panicked.".to_owned())?
            }),
        };
        res.map_err(mj_err)
    }

    fn record_richtext_nonces(&self, rt: RichTextNonceTable) -> Result<(), String> {
        if rt.is_empty() {
            return Ok(());
        }
        self.local_richtext_nonces
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .try_extend(rt)
            .map_err(str::to_owned)
    }

    pub(super) fn cached_or_query<F>(
        &self,
        cache_key: &str,
        run: F,
    ) -> Result<Value, minijinja::Error>
    where
        F: FnOnce() -> Result<Value, minijinja::Error>,
    {
        if let Some(hit) = self
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(cache_key)
            .cloned()
        {
            return Ok(hit);
        }
        let prev = self.query_count.fetch_add(1, Ordering::SeqCst);
        if prev >= MAX_TEMPLATE_QUERIES_PER_REQUEST {
            return Err(mj_err("Template queries exceed limit of 64 per request."));
        }
        let val = run()?;
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(cache_key.to_owned(), val.clone());
        Ok(val)
    }

    fn uncached_query<F>(&self, run: F) -> Result<Value, minijinja::Error>
    where
        F: FnOnce() -> Result<Value, minijinja::Error>,
    {
        let prev = self.query_count.fetch_add(1, Ordering::SeqCst);
        if prev >= MAX_TEMPLATE_QUERIES_PER_REQUEST {
            return Err(mj_err("Template queries exceed limit of 64 per request."));
        }
        run()
    }

    fn handle_od_query(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let mut spec = parse_query_entries_spec(raw, &self.locale)?;
        if spec.exclude_current {
            spec.current_entry_id = self.current_entry_id;
        }
        let is_random = spec.sort.is_random();
        let cache_key = format!("q:{}", spec.cache_key(self.is_preview));
        let run = || {
            let views = self.run_async_read(query_entry_views(
                self.db.clone(),
                spec,
                self.is_preview,
                |rt| self.record_richtext_nonces(rt),
            ))?;
            let json = serde_json::to_value(&views).map_err(|e| mj_err(e.to_string()))?;
            Ok(json_to_safe_value(&json))
        };
        if is_random {
            self.uncached_query(run)
        } else {
            self.cached_or_query(&cache_key, run)
        }
    }

    fn handle_od_query_page(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let mut spec = parse_query_page_spec(raw, &self.locale)?;
        if spec.query.exclude_current {
            spec.query.current_entry_id = self.current_entry_id;
        }
        let is_random = spec.query.sort.is_random();
        let cache_key = spec.cache_key(self.is_preview);
        let run = || {
            let page = self.run_async_read(query_entry_views_page(
                self.db.clone(),
                spec,
                self.is_preview,
                |rt| self.record_richtext_nonces(rt),
            ))?;
            let json = serde_json::to_value(&page).map_err(|e| mj_err(e.to_string()))?;
            Ok(json_to_safe_value(&json))
        };
        if is_random {
            self.uncached_query(run)
        } else {
            self.cached_or_query(&cache_key, run)
        }
    }

    fn handle_od_entry(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let spec = parse_entry_lookup_spec(raw, &self.locale)?;
        let cache_key = format!("e:{}", spec.cache_key(self.is_preview));
        self.cached_or_query(&cache_key, || {
            let view = self.run_async_read(fetch_single_entry_view(
                self.db.clone(),
                spec,
                self.is_preview,
                |rt| self.record_richtext_nonces(rt),
            ))?;
            match view {
                Some(entry) => {
                    let json = serde_json::to_value(&entry).map_err(|e| mj_err(e.to_string()))?;
                    Ok(json_to_safe_value(&json))
                }
                None => Ok(Value::UNDEFINED),
            }
        })
    }

    fn handle_od_terms(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let spec = parse_terms_query_spec(raw, &self.locale)?;
        let cache_key = format!("t:{}", spec.cache_key(self.is_preview));
        self.cached_or_query(&cache_key, || {
            let terms =
                self.run_async_read(fetch_terms_view(self.db.clone(), spec, self.is_preview))?;
            let json = serde_json::to_value(&terms).map_err(|e| mj_err(e.to_string()))?;
            Ok(json_to_safe_value(&json))
        })
    }

    fn handle_od_menu(&self, raw: &[Value]) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        let kw_key = kwargs.get::<Option<String>>("key")?;
        kwargs.assert_all_used()?;
        let pos_key = match pos.len() {
            0 => None,
            1 => Some(
                pos[0]
                    .as_str()
                    .ok_or_else(|| mj_err("od_menu: menu key must be a string."))?
                    .to_owned(),
            ),
            _ => return Err(mj_err("od_menu: expected 1 menu key.")),
        };
        let key = kw_key
            .or(pos_key)
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| mj_err("od_menu: menu key is required."))?;
        if let Some(existing) = self
            .menus
            .get(&key)
            .or_else(|| self.menus.values().find(|m| m.menu_key == key))
        {
            let json = serde_json::to_value(existing).map_err(|e| mj_err(e.to_string()))?;
            return Ok(json_to_safe_value(&json));
        }
        let cache_key = format!("m:{key}:{}", self.locale);
        self.cached_or_query(&cache_key, || {
            let menu = self.run_async_read(resolve_menu_by_key(
                self.db.clone(),
                key.clone(),
                self.locale.clone(),
                self.current_path.clone(),
            ))?;
            let menu = match menu {
                Some(m) if !self.is_preview => {
                    if let Some(ref mf) = self.menu_filter {
                        let mut one = BTreeMap::from([(key.clone(), m)]);
                        let loc = self.locale.clone();
                        let cp = self.current_path.clone();
                        let logged = self.current_customer.is_some();
                        self.run_async_read(async {
                            mf.apply(&mut one, &loc, cp.as_deref(), logged).await;
                            Ok::<_, String>(one.remove(&key))
                        })?
                    } else {
                        Some(m)
                    }
                }
                other => other,
            };
            match menu {
                Some(m) => {
                    let json = serde_json::to_value(&m).map_err(|e| mj_err(e.to_string()))?;
                    Ok(json_to_safe_value(&json))
                }
                None => Ok(Value::UNDEFINED),
            }
        })
    }

    fn lookup_option(&self, raw: &[Value], site_only: bool) -> Result<Value, minijinja::Error> {
        let (pos, kwargs) = from_args::<(&[Value], Kwargs)>(raw)?;
        let kw_key = kwargs.get::<Option<String>>("key")?;
        let kw_default = kwargs.get::<Option<Value>>("default")?;
        kwargs.assert_all_used()?;
        if pos.len() > 2 {
            return Err(mj_err("option helper accepts (key[, default])."));
        }
        let key = kw_key
            .or_else(|| pos.first().and_then(|v| v.as_str().map(str::to_owned)))
            .ok_or_else(|| mj_err("option helper requires a string key."))?;
        let default = kw_default
            .or_else(|| pos.get(1).cloned())
            .filter(|v| !v.is_undefined())
            .unwrap_or(Value::UNDEFINED);
        if key.starts_with('_') {
            return Ok(default);
        }
        let found = if site_only {
            self.site_options.get(&key)
        } else {
            self.theme_options
                .get(&key)
                .or_else(|| self.site_options.get(&key))
        };
        Ok(found.map_or(default, json_to_safe_value))
    }
}

impl TemplateQueryExecutor for TemplateQueryBridge {
    fn commerce_session(&self) -> Option<bool> {
        self.cart_used
            .as_ref()?
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Some(self.current_customer.is_some())
    }
    fn install_into(self: Arc<Self>, env: &mut Environment<'_>) {
        let b = Arc::clone(&self);
        env.add_function("od_query", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_query(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_query_page", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_query_page(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_entry", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_entry(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_terms", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_terms(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_menu", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_menu(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_option", move |rest: Rest<ValueOrKwargs>| {
            b.lookup_option(&rest.into_values(), false)
        });
        let b = Arc::clone(&self);
        env.add_function("od_site_option", move |rest: Rest<ValueOrKwargs>| {
            b.lookup_option(&rest.into_values(), true)
        });
        let b = Arc::clone(&self);
        env.add_function("od_products", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_products(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_product", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_product(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_cart", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_cart(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_money", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_money(&rest.into_values())
        });
        let b = Arc::clone(&self);
        env.add_function("od_product_reviews", move |rest: Rest<ValueOrKwargs>| {
            b.handle_od_product_reviews(&rest.into_values())
        });
        let b = self;
        env.add_function("od_customer", move || -> Value {
            match &b.current_customer {
                Some(cust) => match serde_json::to_value(cust) {
                    Ok(val) => json_to_safe_value(&val),
                    Err(_) => Value::from(()),
                },
                None => Value::from(()),
            }
        });
    }

    fn load_commerce_cart_json(&self) -> Option<serde_json::Value> {
        self.load_commerce_cart_json_inner().ok()
    }

    fn drain_richtext_nonces(&self, target: &mut RichTextNonceTable) -> Result<(), &'static str> {
        let taken = {
            let mut guard = self
                .local_richtext_nonces
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *guard)
        };
        if taken.is_empty() {
            return Ok(());
        }
        target.try_extend(taken)
    }
}

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::commerce::csv_scanner::{
    COMMERCE_IMPORT_MAX_BYTES, COMMERCE_IMPORT_MAX_CELL_BYTES, COMMERCE_IMPORT_MAX_COLS,
    COMMERCE_IMPORT_MAX_ROWS, CsvParseBounds, detect_csv_delimiter, parse_csv_bytes_with_bounds,
};
use crate::commerce::{CurrencyConfig, ProductKind, ProductOptionInput};
use crate::import::{
    ImportWarningSeverity, MAX_COMMERCE_PRODUCTS, clean_wp_html, normalize_entry_title,
};

use super::price_weight::{
    clamp_external_key, parse_localized_price_to_minor, parse_weight_to_grams,
};
use super::types::{
    CommerceParseError, CommerceParsedCatalog, CommerceWeightUnit, ImportedCommerceTerm,
    ImportedProductRecord, ImportedProductVariant, assign_cover_and_gallery, clamp_option_name,
    finalize_product_options_and_variants, push_commerce_warning, register_category_path,
    register_tag_name, sanitize_header_token, sanitize_http_url, split_escaped_comma_list,
};

#[derive(Default)]
struct Cols {
    handle: Option<usize>,
    title: Option<usize>,
    body: Option<usize>,
    cat: Option<usize>,
    kind_type: Option<usize>,
    tags: Option<usize>,
    published: Option<usize>,
    status: Option<usize>,
    gift: Option<usize>,
    opt_names: [Option<usize>; 3],
    opt_vals: [Option<usize>; 3],
    sku: Option<usize>,
    grams: Option<usize>,
    tracker: Option<usize>,
    qty: Option<usize>,
    price: Option<usize>,
    compare_at: Option<usize>,
    req_ship: Option<usize>,
    taxable: Option<usize>,
    var_img: Option<usize>,
    cost: Option<usize>,
    img_src: Option<usize>,
    img_pos: Option<usize>,
}

struct ShopifyCtx<'a> {
    c: Cols,
    currency: &'a CurrencyConfig,
    cat: CommerceParsedCatalog,
    cat_map: BTreeMap<String, ImportedCommerceTerm>,
    cat_order: Vec<String>,
    tag_map: BTreeMap<String, ImportedCommerceTerm>,
    tag_order: Vec<String>,
}

impl<'a> ShopifyCtx<'a> {
    fn warn(&mut self, code: &str, ext: Option<&str>, msg: &str) {
        let (w, t) = (&mut self.cat.warnings, &mut self.cat.total_warnings);
        push_commerce_warning(w, t, code, ImportWarningSeverity::Warning, ext, msg);
    }

    fn info(&mut self, code: &str, ext: &str, msg: &str) {
        let (w, t) = (&mut self.cat.warnings, &mut self.cat.total_warnings);
        push_commerce_warning(w, t, code, ImportWarningSeverity::Info, Some(ext), msg);
    }

    fn parse_status(&mut self, primary: &[String], ext: &str) -> String {
        let st = cell(primary, self.c.status).trim().to_ascii_lowercase();
        let pb = cell(primary, self.c.published);
        if st.is_empty() {
            return if pb.trim().is_empty() || flag_in(pb, &["true", "1", "yes"]) {
                "published"
            } else {
                "draft"
            }
            .into();
        }
        if st == "active" && !flag_in(pb, &["false", "0", "no"]) {
            return "published".into();
        }
        match st.as_str() {
            "active" => {
                let m = "Active Shopify product with Published=FALSE imported as draft.";
                self.info("shopify_unpublished_product_drafted", ext, m);
            }
            "archived" => {
                self.info(
                    "shopify_archived_product_drafted",
                    ext,
                    "Archived product drafted.",
                );
            }
            _ => {}
        }
        "draft".into()
    }

    fn parse_variant_row(
        &mut self,
        rn: usize,
        r: &[String],
        handle: &str,
        ext: &str,
        pw: &mut bool,
        first: bool,
    ) -> Option<(ImportedProductVariant, bool, bool, [String; 3])> {
        let rp = cell(r, self.c.price).trim();
        let Some(price_minor) = parse_localized_price_to_minor(rp, self.currency) else {
            *pw = true;
            let msg = format!("Row {rn} for '{handle}' skipped: invalid price '{rp}'.");
            self.warn("invalid_product_price", Some(ext), &msg);
            return None;
        };
        let rc = cell(r, self.c.compare_at).trim();
        let compare_at_minor = if rc.is_empty() {
            None
        } else if let Some(cmp) = parse_localized_price_to_minor(rc, self.currency) {
            (cmp > price_minor).then_some(cmp)
        } else {
            let msg = format!("Ignored invalid Compare At Price '{rc}' at row {rn}.");
            self.warn("shopify_invalid_compare_at_price", Some(ext), &msg);
            None
        };
        let cost = cell(r, self.c.cost).trim();
        let cost_minor = (!cost.is_empty())
            .then(|| parse_localized_price_to_minor(cost, self.currency))
            .flatten();
        let (track_inventory, stock_qty) = parse_inventory(r, &self.c);
        let sku = cell(r, self.c.sku).trim();
        let grams = parse_weight_to_grams(cell(r, self.c.grams), CommerceWeightUnit::Grams);
        let var = ImportedProductVariant {
            external_id: String::new(),
            sku: (!sku.is_empty()).then(|| sku.to_owned()),
            title: None,
            option1: None,
            option2: None,
            option3: None,
            price_minor,
            compare_at_minor,
            cost_minor,
            track_inventory,
            stock_qty,
            weight_grams: grams,
            image_url: sanitize_http_url(cell(r, self.c.var_img)),
            is_default: first,
        };
        let req_ship = !flag_in(cell(r, self.c.req_ship), &["false", "0", "no"]);
        let taxable = !flag_in(cell(r, self.c.taxable), &["false", "0", "no"]);
        let opts = self.c.opt_vals.map(|c| cell(r, c).trim().to_owned());
        Some((var, req_ship, taxable, opts))
    }

    fn build_variants(
        &mut self,
        rows: Vec<(ImportedProductVariant, [String; 3])>,
        primary: &[String],
        group: &[(usize, &[String])],
        ext: &str,
    ) -> Option<(
        ProductKind,
        Vec<ProductOptionInput>,
        Vec<ImportedProductVariant>,
    )> {
        let active: Vec<usize> = (0..3)
            .filter(|&k| rows.iter().any(|(_, o)| !o[k].is_empty()))
            .collect();
        let o1n = inherit_str(primary, group, self.c.opt_names[0]);
        let simple = rows.len() == 1
            && (active.is_empty()
                || (active == [0]
                    && (o1n.is_empty() || o1n.eq_ignore_ascii_case("title"))
                    && (rows[0].1[0].is_empty()
                        || rows[0].1[0].eq_ignore_ascii_case("default title"))));
        if simple {
            let mut v = rows.into_iter().next()?.0;
            v.external_id = clamp_external_key("variant:", &format!("variant:{ext}:default"));
            v.title = Some("Default".to_owned());
            (v.option1, v.option2, v.option3, v.is_default) = (None, None, None, true);
            let (w, t) = (&mut self.cat.warnings, &mut self.cat.total_warnings);
            let (_, vars) = finalize_product_options_and_variants(&[], vec![v], ext, w, t);
            return (!vars.is_empty()).then_some((ProductKind::Simple, Vec::new(), vars));
        }
        let mut raw_vars = Vec::with_capacity(rows.len());
        let raw_names: Vec<String> = if !active.is_empty() {
            for (i, (mut vr, ro)) in rows.into_iter().enumerate() {
                let mut slots: [Option<String>; 3] = [None, None, None];
                let mut parts = Vec::with_capacity(active.len());
                for (slot, &ax) in active.iter().enumerate() {
                    let t = ro[ax].trim();
                    parts.push(if t.is_empty() { "Default" } else { t });
                    if !t.is_empty() {
                        slots[slot] = Some(t.to_owned());
                    }
                }
                (vr.option1, vr.option2, vr.option3) =
                    (slots[0].take(), slots[1].take(), slots[2].take());
                let key = format!("variant:{ext}:{}", parts.join("|"));
                vr.external_id = clamp_external_key("variant:", &key);
                vr.is_default = i == 0;
                raw_vars.push(vr);
            }
            active
                .iter()
                .map(|&k| clamp_option_name(inherit_str(primary, group, self.c.opt_names[k]), k))
                .collect()
        } else {
            let mut used = HashSet::with_capacity(rows.len());
            for (i, (mut vr, _)) in rows.into_iter().enumerate() {
                let base = vr
                    .sku
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Variant {}", i + 1));
                let mut cand = base.clone();
                let mut n = i + 1;
                while !used.insert(cand.clone()) {
                    cand = format!("{base}-{n}");
                    n += 1;
                }
                (vr.option1, vr.option2, vr.option3) = (Some(cand.clone()), None, None);
                vr.external_id = clamp_external_key("variant:", &format!("variant:{ext}:{cand}"));
                vr.is_default = i == 0;
                raw_vars.push(vr);
            }
            vec!["Variant".to_owned()]
        };
        let (w, t) = (&mut self.cat.warnings, &mut self.cat.total_warnings);
        let (opts, vars) = finalize_product_options_and_variants(&raw_names, raw_vars, ext, w, t);
        (!vars.is_empty() && !opts.is_empty()).then_some((ProductKind::Variable, opts, vars))
    }

    fn collect_taxonomies(&mut self, primary: &[String]) -> (Vec<String>, Vec<String>) {
        let mut cats = Vec::new();
        let rc = cell(primary, self.c.cat).trim();
        if !rc.is_empty() {
            let segs: Vec<String> = rc
                .split('>')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            if let Some(id) = register_category_path(&segs, &mut self.cat_map, &mut self.cat_order)
            {
                cats.push(id);
            }
        }
        let rt = cell(primary, self.c.kind_type).trim();
        if !rt.is_empty()
            && let Some(id) =
                register_category_path(&[rt.to_owned()], &mut self.cat_map, &mut self.cat_order)
            && !cats.contains(&id)
        {
            cats.push(id);
        }
        let mut tags = Vec::new();
        for tag in split_escaped_comma_list(cell(primary, self.c.tags)) {
            if let Some(id) = register_tag_name(&tag, &mut self.tag_map, &mut self.tag_order)
                && !tags.contains(&id)
            {
                tags.push(id);
            }
        }
        (cats, tags)
    }
}

fn cell(row: &[String], col: Option<usize>) -> &str {
    col.and_then(|i| row.get(i))
        .map(String::as_str)
        .unwrap_or("")
}

fn flag_in(raw: &str, set: &[&str]) -> bool {
    set.contains(&raw.trim().to_ascii_lowercase().as_str())
}

fn strip_dot_zeros(raw: &str) -> Option<&str> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some((h, f)) = t.split_once('.')
        && !h.is_empty()
        && !f.is_empty()
        && f.bytes().all(|b| b == b'0')
    {
        return Some(h);
    }
    Some(t)
}

fn scan_shopify_csv(raw: &[u8]) -> Result<(Cols, Vec<(usize, Vec<String>)>), CommerceParseError> {
    if raw.starts_with(b"\xFF\xFE") || raw.starts_with(b"\xFE\xFF") {
        return Err(CommerceParseError::CsvInvalid(
            "CSV uses unsupported UTF-16 encoding; export UTF-8 CSV.".into(),
        ));
    }
    let bounds = CsvParseBounds {
        max_bytes: COMMERCE_IMPORT_MAX_BYTES,
        max_rows: COMMERCE_IMPORT_MAX_ROWS,
        max_cols: COMMERCE_IMPORT_MAX_COLS,
        max_cell_bytes: COMMERCE_IMPORT_MAX_CELL_BYTES,
        delimiter: detect_csv_delimiter(raw),
    };
    let rows = parse_csv_bytes_with_bounds(raw, &bounds).map_err(|e| {
        if e.message.contains("vượt quá giới hạn") {
            CommerceParseError::QuotaExceeded("Shopify CSV exceeds size or row quota.")
        } else {
            CommerceParseError::CsvInvalid(e.message)
        }
    })?;
    let Some((_, hdr)) = rows.first() else {
        return Err(CommerceParseError::CsvInvalid(
            "Shopify CSV file is empty.".into(),
        ));
    };
    let mut c = Cols::default();
    for (idx, h) in hdr.iter().enumerate() {
        let slot = match sanitize_header_token(h).as_str() {
            "handle" => &mut c.handle,
            "title" => &mut c.title,
            "body (html)" => &mut c.body,
            "product category" | "standardized product type" => &mut c.cat,
            "type" | "custom product type" => &mut c.kind_type,
            "tags" => &mut c.tags,
            "published" => &mut c.published,
            "status" => &mut c.status,
            "gift card" => &mut c.gift,
            "option1 name" | "option 1 name" => &mut c.opt_names[0],
            "option1 value" | "option 1 value" => &mut c.opt_vals[0],
            "option2 name" | "option 2 name" => &mut c.opt_names[1],
            "option2 value" | "option 2 value" => &mut c.opt_vals[1],
            "option3 name" | "option 3 name" => &mut c.opt_names[2],
            "option3 value" | "option 3 value" => &mut c.opt_vals[2],
            "variant sku" => &mut c.sku,
            "variant grams" => &mut c.grams,
            "variant inventory tracker" => &mut c.tracker,
            "variant inventory qty" => &mut c.qty,
            "variant price" => &mut c.price,
            "variant compare at price" => &mut c.compare_at,
            "variant requires shipping" => &mut c.req_ship,
            "variant taxable" => &mut c.taxable,
            "variant image" => &mut c.var_img,
            "cost per item" => &mut c.cost,
            "image src" => &mut c.img_src,
            "image position" => &mut c.img_pos,
            _ => continue,
        };
        slot.get_or_insert(idx);
    }
    if c.handle.is_none() || c.title.is_none() || c.price.is_none() {
        return Err(CommerceParseError::CsvInvalid(
            "Shopify CSV is missing Handle, Title, or Variant Price.".into(),
        ));
    }
    Ok((c, rows))
}

fn parse_inventory(row: &[String], c: &Cols) -> (bool, i64) {
    let qty = strip_dot_zeros(cell(row, c.qty))
        .and_then(|s| s.parse::<i64>().ok())
        .map(|n| n.max(0));
    if c.tracker.is_some() {
        return if !cell(row, c.tracker).trim().is_empty() {
            (true, qty.unwrap_or(0))
        } else {
            (false, 0)
        };
    }
    qty.map_or((false, 0), |q| (true, q))
}

fn is_image_only_row(row: &[String], c: &Cols) -> bool {
    let o1 = cell(row, c.opt_vals[0]).trim();
    let empties = [
        c.price,
        c.compare_at,
        c.sku,
        c.var_img,
        c.opt_vals[1],
        c.opt_vals[2],
    ];
    cell(row, c.title).trim().is_empty()
        && !cell(row, c.img_src).trim().is_empty()
        && empties.iter().all(|&col| cell(row, col).trim().is_empty())
        && (o1.is_empty() || o1.eq_ignore_ascii_case("default title"))
}

fn inherit_str<'a>(
    primary: &'a [String],
    group: &[(usize, &'a [String])],
    col: Option<usize>,
) -> &'a str {
    let p = cell(primary, col).trim();
    if !p.is_empty() {
        return p;
    }
    group
        .iter()
        .map(|(_, r)| cell(r, col).trim())
        .find(|s| !s.is_empty())
        .unwrap_or("")
}

fn collect_gallery(group: &[(usize, &[String])], c: &Cols) -> (Option<String>, Vec<String>) {
    let mut entries = Vec::new();
    for (idx, (_, r)) in group.iter().enumerate() {
        if let Some(url) = sanitize_http_url(cell(r, c.img_src)) {
            let pos = strip_dot_zeros(cell(r, c.img_pos))
                .and_then(|s| s.parse::<i64>().ok())
                .filter(|&n| n >= 1)
                .unwrap_or(i64::MAX);
            entries.push((pos, idx, url));
        }
    }
    entries.sort_by_key(|(pos, idx, _)| (*pos, *idx));
    assign_cover_and_gallery(entries.into_iter().map(|(_, _, u)| u).collect())
}

/// Parses a standard Shopify Products CSV export (`Products -> Export`) into a normalized `CommerceParsedCatalog`.
pub fn parse_shopify_csv_bytes(
    raw: &[u8],
    currency: &CurrencyConfig,
    strip_shortcodes: bool,
) -> Result<CommerceParsedCatalog, CommerceParseError> {
    let (c, rows) = scan_shopify_csv(raw)?;
    let mut ctx = ShopifyCtx {
        c,
        currency,
        cat: CommerceParsedCatalog::default(),
        cat_map: BTreeMap::new(),
        cat_order: Vec::new(),
        tag_map: BTreeMap::new(),
        tag_order: Vec::new(),
    };
    if rows.len() <= 1 {
        return Ok(ctx.cat);
    }

    let mut handle_idx: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<(String, String, Vec<(usize, &[String])>)> = Vec::new();
    for (row_num, r) in rows.iter().skip(1) {
        if r.iter().all(|s| s.trim().is_empty()) {
            continue;
        }
        let raw_handle = cell(r, ctx.c.handle).trim();
        if raw_handle.is_empty() {
            let msg = format!("Row {row_num} is missing Shopify Handle and was skipped.");
            ctx.warn("shopify_missing_handle", None, &msg);
            continue;
        }
        let norm = raw_handle.to_ascii_lowercase();
        if let Some(&idx) = handle_idx.get(&norm) {
            groups[idx].2.push((*row_num, r));
        } else {
            if groups.len() >= MAX_COMMERCE_PRODUCTS {
                return Err(CommerceParseError::QuotaExceeded(
                    "Shopify CSV exceeds 2,500 products limit.",
                ));
            }
            handle_idx.insert(norm.clone(), groups.len());
            groups.push((norm, raw_handle.to_owned(), vec![(*row_num, r)]));
        }
    }

    for (handle_norm, raw_handle, group) in groups {
        let ext = clamp_external_key("product:", &format!("product:{handle_norm}"));
        let img_only: Vec<bool> = group
            .iter()
            .map(|(_, r)| is_image_only_row(r, &ctx.c))
            .collect();
        let p_idx = group
            .iter()
            .position(|(_, r)| !cell(r, ctx.c.title).trim().is_empty())
            .or_else(|| img_only.iter().position(|&flag| !flag))
            .unwrap_or(0);
        let (_, primary) = group[p_idx];
        if flag_in(cell(primary, ctx.c.gift), &["true", "1", "yes"]) {
            let msg = format!("Skipped Shopify Gift Card product '{raw_handle}'.");
            ctx.info("shopify_gift_card_skipped", &ext, &msg);
            continue;
        }

        let (mut cover_image_url, gallery_image_urls) = collect_gallery(&group, &ctx.c);
        let (mut vars, mut req_ship, mut taxable) = (Vec::new(), false, false);
        let (mut first_var_img, mut had_pw) = (None, false);
        for (idx, &(rn, r)) in group.iter().enumerate() {
            if img_only[idx] {
                continue;
            }
            if let Some((vr, rs, tx, opts)) =
                ctx.parse_variant_row(rn, r, &raw_handle, &ext, &mut had_pw, vars.is_empty())
            {
                req_ship |= rs;
                taxable |= tx;
                if first_var_img.is_none() && vr.image_url.is_some() {
                    first_var_img = vr.image_url.clone();
                }
                vars.push((vr, opts));
            }
        }
        if vars.is_empty() {
            if !had_pw {
                let msg = format!("Skipped Shopify handle '{raw_handle}': no valid variants.");
                ctx.warn("shopify_orphan_rows_skipped", Some(&ext), &msg);
            }
            continue;
        }

        let raw_title = cell(primary, ctx.c.title).trim();
        let title_src = if raw_title.is_empty() {
            let msg = format!("Product '{raw_handle}' lacked Title; used handle.");
            ctx.info("shopify_missing_title_fallback", &ext, &msg);
            raw_handle.as_str()
        } else {
            raw_title
        };
        let (title, clamped) = normalize_entry_title(title_src, &ext);
        if clamped {
            ctx.info(
                "entry_title_clamped",
                &ext,
                "Product title exceeded 200 chars and was clamped.",
            );
        }
        let raw_status = ctx.parse_status(primary, &ext);
        let description_html = clean_wp_html(cell(primary, ctx.c.body), strip_shortcodes);
        let (category_external_ids, tag_external_ids) = ctx.collect_taxonomies(primary);
        if cover_image_url.is_none() {
            cover_image_url = first_var_img;
        }
        let weight_grams = vars.first().map_or(0, |(v, _)| v.weight_grams);
        let Some((product_kind, options, variants)) =
            ctx.build_variants(vars, primary, &group, &ext)
        else {
            continue;
        };

        ctx.cat.products.push(ImportedProductRecord {
            external_id: ext,
            title,
            raw_slug: raw_handle,
            raw_status,
            description_html,
            excerpt: String::new(),
            product_kind,
            requires_shipping: req_ship,
            taxable,
            weight_grams,
            options,
            variants,
            cover_image_url,
            gallery_image_urls,
            category_external_ids,
            tag_external_ids,
        });
    }
    ctx.cat.categories = ctx
        .cat_order
        .into_iter()
        .filter_map(|k| ctx.cat_map.remove(&k))
        .collect();
    ctx.cat.tags = ctx
        .tag_order
        .into_iter()
        .filter_map(|k| ctx.tag_map.remove(&k))
        .collect();
    Ok(ctx.cat)
}

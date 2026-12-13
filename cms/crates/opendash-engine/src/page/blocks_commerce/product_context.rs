use super::super::{
    blocks_interactive::active_child_nodes,
    blocks_layout::{NativeParentInfo, render_column, render_row, render_stack},
    blocks_layout_grid::resolve_loop_child_parent,
    scoped_css::loop_node_scope,
};
use super::BuilderRenderContext;
use opendash_core::builder::{MAX_BUILDER_DEPTH, MAX_BUILDER_NODES};

fn inspect(
    nodes: &[BlockNode],
    state: &BuilderRenderContext,
    depth: usize,
    remaining: &mut usize,
) -> Option<bool> {
    if !nodes.is_empty() && depth > MAX_BUILDER_DEPTH {
        return None;
    }
    *remaining = remaining.checked_sub(nodes.len())?;
    let mut picker = false;
    for (node, _) in active_child_nodes(nodes, &state.declared_blocks) {
        match node.block_id.as_str() {
            "core/product-variants" => picker = true,
            "core/row" | "core/column" | "core/stack" | "core/commerce-condition" => {
                picker |= inspect(&node.children, state, depth + 1, remaining)?
            }
            _ => {}
        }
    }
    Some(picker)
}

fn configured(n: &BlockNode, parent: NativeParentInfo) -> bool {
    let keys: &[&str] = match n.block_id.as_str() {
        "core/row" => &[
            "layout_mode",
            "columns",
            "stack_below",
            "equal_rows",
            "reverse_mobile",
            "h_align",
            "v_align",
        ],
        "core/column" => &[
            "span",
            "row_span",
            "order",
            "text_align",
            "v_align",
            "sticky",
            "sticky_offset",
            "surface",
            "radius",
            "z_index",
        ],
        _ => &[
            "direction",
            "wrap",
            "align",
            "justify",
            "max_width",
            "center_box",
            "surface",
            "radius",
            "z_index",
        ],
    };
    n.props
        .keys()
        .any(|k| matches!(k.as_str(), "gap" | "padding" | "margin") || keys.contains(&k.as_str()))
        || (n.block_id == "core/column" && parent.layout_mode.is_some())
        || (n.block_id == "core/row"
            && n.children
                .iter()
                .any(|c| c.block_id == "core/column" && c.props.contains_key("span")))
}

fn render_children(
    nodes: &[BlockNode],
    state: &BuilderRenderContext,
    scope: &str,
    parent: NativeParentInfo,
    html: &mut String,
    flags: (bool, bool),
    leaf: &mut impl FnMut(&BlockNode, &mut String),
) {
    for (index, (n, def)) in active_child_nodes(nodes, &state.declared_blocks)
        .into_iter()
        .enumerate()
    {
        if n.block_id == "core/commerce-condition" {
            let pred = n
                .props
                .get("predicate")
                .and_then(|v| v.as_str())
                .unwrap_or("in_stock");
            let active = match pred {
                "in_stock" => flags.0,
                "on_sale" => flags.1,
                _ => continue,
            };
            let negate = n
                .props
                .get("negate")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            html.push_str(&format!(
                r#"<div data-od-condition="{pred}" data-negate="{negate}" {}>"#,
                if active == negate { "hidden" } else { "" }
            ));
            render_children(&n.children, state, scope, parent, html, flags, leaf);
            html.push_str("</div>");
            continue;
        }
        if let Some(label) = n
            .props
            .get("label")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            html.push_str(&format!("<span>{}</span>", esc(label)));
        }
        if !matches!(
            n.block_id.as_str(),
            "core/row" | "core/column" | "core/stack"
        ) {
            leaf(n, html);
            continue;
        }
        let native = configured(n, parent);
        let active = active_child_nodes(&n.children, &state.declared_blocks);
        let child_parent = if native {
            resolve_loop_child_parent(n, &active)
        } else {
            NativeParentInfo::default()
        };
        let mut inner = String::new();
        render_children(
            &n.children,
            state,
            scope,
            child_parent,
            &mut inner,
            flags,
            leaf,
        );
        let fields = &def.schema.schema.fields;
        let shell = match n.block_id.as_str() {
            "core/row" if !native => {
                format!(r#"<div class="grid grid-cols-1 md:grid-cols-2 gap-4">{inner}</div>"#)
            }
            _ if !native => format!(r#"<div class="flex flex-col gap-3 min-w-0">{inner}</div>"#),
            "core/row" => render_row(n, fields, &active, &inner),
            "core/column" => render_column(
                n,
                fields,
                &inner,
                NativeParentInfo {
                    child_index: index,
                    ..parent
                },
            ),
            _ => render_stack(n, fields, &inner),
        };
        let id = esc(&loop_node_scope(scope, None, &n.id));
        html.push_str(&shell.replacen("<div ", &format!(r#"<div data-od-node-scope="{id}" "#), 1));
    }
}

use super::super::escape_html as esc;
use super::{ProductView, render_product_gallery_html};
use opendash_core::builder::BlockNode;

pub(super) fn render(
    state: &BuilderRenderContext,
    scope: &str,
    card: &BlockNode,
    p: &ProductView,
    vi: bool,
    preview: bool,
) -> String {
    let Some(variant) = p
        .variants
        .iter()
        .find(|v| v.is_default)
        .or_else(|| p.variants.first())
    else {
        return String::new();
    };
    let mut html = String::from(
        "<article class=\"od-product-card\" data-od-product-context><form method=\"post\" action=\"/api/public/commerce/cart/items\">",
    );
    let mut has_picker = false;
    let mut has_qty = false;
    let stock = if vi {
        ["Hết hàng", "Còn hàng"]
    } else {
        ["Out of stock", "In stock"]
    };
    let mut remaining = MAX_BUILDER_NODES;
    let Some(can_choose) = inspect(&card.children, state, 1, &mut remaining) else {
        return String::new();
    };
    render_children(
        &card.children,
        state,
        scope,
        NativeParentInfo::default(),
        &mut html,
        (
            variant.in_stock,
            variant
                .compare_at_minor
                .is_some_and(|p| p > variant.price_minor),
        ),
        &mut |n, html| {
            let text = |key: &str| esc(n.props.get(key).and_then(|x| x.as_str()).unwrap_or(""));
            match n.block_id.as_str() {
                "core/product-field" => {
                    let fallback = text("fallback");
                    let safe = |s: &&str| {
                        crate::template_sec::validate_safe_url(s).is_ok() && !s.is_empty()
                    };
                    match n.props.get("source").and_then(|v|v.as_str()).unwrap_or("title") {
                        "title"=>html.push_str(&esc(&p.title)),
                        "price"=>html.push_str(&format!("<span data-od-card-price>{}</span>",esc(&variant.price_formatted))),
                        "stock"=>html.push_str(&format!(r#"<span aria-live="polite" data-od-card-stock data-off="{}" data-on="{}">{}</span>"#,stock[0],stock[1],stock[variant.in_stock as usize])),
                        "url"=>if let Some(url)=p.url.as_deref().filter(safe){html.push_str(&format!(r#"<a href="{}">{}</a>"#,esc(url),esc(&p.title)))}else{html.push_str(&fallback)},
                        "image"=>if let Some(url)=variant.image_url.as_deref().or(p.thumbnail_url.as_deref()).filter(safe){html.push_str(&format!(r#"<img data-od-card-image src="{}" alt="{}">"#,esc(url),esc(&p.title)))}else{html.push_str(&fallback)},
                        "attribute"=>{
                            let key=text("attribute");
                            let values=p.variants.iter().map(|v|{
                                let attrs=&state.commerce.public_attributes;
                                let value=attrs.get(&(p.entry_id,v.id,key.clone())).or_else(||attrs.get(&(p.entry_id,0,key.clone()))).map(|l|l.join(", ")).unwrap_or_else(||n.props.get("fallback").and_then(|x|x.as_str()).unwrap_or("").to_owned());
                                (v.id.to_string(),value)
                            }).collect::<std::collections::BTreeMap<_,_>>();
                            html.push_str(&format!(r#"<span data-od-field-values="{}">{}</span>"#,esc(&serde_json::to_string(&values).unwrap_or_default()),esc(&values[&variant.id.to_string()])));
                        },
                        _=>{}
                    }
                }
                "core/entry-title" => html.push_str(&format!(
                    "<h3><a href=\"{}\">{}</a></h3>",
                    esc(p.url.as_deref().unwrap_or("#")),
                    esc(&p.title)
                )),
                "core/entry-featured-image" => {
                    if let Some(url) = &p.thumbnail_url {
                        html.push_str(&format!(
                            "<img data-od-card-image src=\"{}\" alt=\"{}\">",
                            esc(url),
                            esc(&p.title)
                        ));
                    }
                }
                "core/product-gallery" => html.push_str(&render_product_gallery_html(p, true)),
                "core/product-price" => html.push_str(&format!(
                    "<span data-od-card-price>{}</span> <del data-od-card-compare>{}</del>",
                    esc(&variant.price_formatted),
                    esc(variant.compare_at_formatted.as_deref().unwrap_or(""))
                )),
                "core/product-stock" => {
                    html.push_str(&format!("<span aria-live=\"polite\" data-od-card-stock data-off=\"{}\" data-on=\"{}\">{}</span>",stock[0],stock[1],stock[variant.in_stock as usize]));
                    if n.props
                        .get("show_sku")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true)
                    {
                        html.push_str(&format!(
                            " <span data-od-card-sku>{}</span>",
                            esc(variant.sku.as_deref().unwrap_or(""))
                        ));
                    }
                }
                "core/product-rating" => html.push_str(&format!(
                    "<span>★ {:.1} ({})</span>",
                    p.rating_avg.unwrap_or_default(),
                    p.review_count
                )),
                "core/product-attributes" => {
                    for o in &p.options {
                        html.push_str(&format!(
                            "<p>{}: {}</p>",
                            esc(&o.name),
                            esc(&o.values.join(", "))
                        ));
                    }
                }
                "core/product-variants" => {
                    has_picker = true;
                    html.push_str(if vi {
                        "<label>Phân loại "
                    } else {
                        "<label>Variant "
                    });
                    html.push_str("<select required name=\"variant_id\">");
                    for v in &p.variants {
                        let name = [&v.option1, &v.option2, &v.option3]
                            .into_iter()
                            .flatten()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(" / ");
                        html.push_str(&format!("<option value=\"{}\" data-sale=\"{}\" data-price=\"{}\" data-compare=\"{}\" data-sku=\"{}\" data-image=\"{}\" {} {}>{} — {} {}</option>",v.id,v.compare_at_minor.is_some_and(|price|price>v.price_minor),esc(&v.price_formatted),esc(v.compare_at_formatted.as_deref().unwrap_or("")),esc(v.sku.as_deref().unwrap_or("")),esc(v.image_url.as_deref().unwrap_or("")),if v.id==variant.id{"selected"}else{""},if v.in_stock{""}else{"disabled"},esc(if name.is_empty(){&v.title}else{&name}),esc(&v.price_formatted),if v.in_stock{""}else{stock[0]}));
                    }
                    html.push_str("</select></label>");
                }
                "core/product-quantity" => {
                    has_qty = true;
                    html.push_str(if vi {
                        "<label>Số lượng "
                    } else {
                        "<label>Quantity "
                    });
                    html.push_str(
                    "<input name=\"qty\" type=\"number\" min=\"1\" required value=\"1\"></label>",
                );
                }
                "core/product-add-to-cart" => {
                    let mut label = text("button_label");
                    if label.is_empty() {
                        label = if vi {
                            "Thêm vào giỏ"
                        } else {
                            "Add to cart"
                        }
                        .to_owned();
                    }
                    let sticky =
                        if n.props.get("sticky_mobile").and_then(|v| v.as_bool()) == Some(true) {
                            "sticky bottom-0 md:static"
                        } else {
                            ""
                        };
                    html.push_str(&format!(
                        "<button class=\"{sticky}\" type=\"submit\" {}>{label}</button>",
                        if preview
                            || (!can_choose && p.variants.len() != 1)
                            || !p.variants.iter().any(|v| v.in_stock)
                        {
                            "disabled"
                        } else {
                            ""
                        }
                    ));
                }
                "core/badge" => html.push_str(&text("text")),
                _ => {}
            }
        },
    );
    if !has_picker {
        if p.variants.len() == 1 && variant.in_stock {
            html.push_str(&format!(
                "<input type=\"hidden\" name=\"variant_id\" value=\"{}\">",
                variant.id
            ));
        } else {
            html.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                esc(p.url.as_deref().unwrap_or("#")),
                esc(&p.title)
            ));
        }
    }
    if !has_qty {
        html.push_str("<input type=\"hidden\" name=\"qty\" value=\"1\">");
    }
    html.push_str("<output aria-live=\"polite\"></output></form></article>");
    html
}

#[test]
fn legacy_layout_requires_explicit_props() {
    let mut n: BlockNode = serde_json::from_value(
        serde_json::json!({"id":"example","block_id":"core/row","props":{"label":"sample"}}),
    )
    .unwrap();
    for block in ["core/stack", "core/column", "core/row"] {
        n.block_id = block.into();
        assert!(!configured(&n, Default::default()));
        for k in ["padding", "gap"] {
            n.props.insert(k.into(), 0.into());
            assert!(configured(&n, Default::default()));
            n.props.remove(k);
        }
    }
    let mut child = n.clone();
    child.block_id = "core/column".into();
    child.props.insert("span".into(), 6.into());
    n.children.push(child);
    assert!(configured(&n, Default::default()));
}

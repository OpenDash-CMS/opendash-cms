use super::super::{
    blocks_interactive::active_child_nodes,
    blocks_layout::{NativeParentInfo, render_column, render_row, render_stack},
    blocks_layout_grid::resolve_loop_child_parent,
    blocks_layout_surface::{block_spacing_wrappers, box_surface_classes, wrap_margin_if_needed},
    blocks_leaf::render_spacer_html,
    blocks_leaf_content::{render_divider, render_heading, render_icon, render_text},
    scoped_css::loop_node_scope,
};
use super::{BuilderRenderContext, commerce_props, product_context_controls as ctrl};
use crate::{error::ApiResult, template_sec::RenderBudget};
use opendash_core::builder::{MAX_BUILDER_DEPTH, MAX_BUILDER_NODES};

fn inject_node_scope(frag: String, scope_id: &str) -> String {
    if frag.is_empty() {
        return frag;
    }
    let trimmed = frag.trim_start();
    if let Some(gt) = trimmed.find('>') {
        let offset = frag.len() - trimmed.len();
        let insert_at = if trimmed[..gt].ends_with('/') {
            offset + gt - 1
        } else {
            offset + gt
        };
        let mut out = String::with_capacity(frag.len() + scope_id.len() + 24);
        out.push_str(&frag[..insert_at]);
        out.push_str(&format!(r#" data-od-node-scope="{}""#, esc(scope_id)));
        out.push_str(&frag[insert_at..]);
        out
    } else {
        frag
    }
}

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
    leaf: &mut impl FnMut(&BlockNode, &mut String) -> ApiResult<()>,
) -> ApiResult<()> {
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
            render_children(&n.children, state, scope, parent, html, flags, leaf)?;
            html.push_str("</div>");
            continue;
        }
        if !matches!(
            n.block_id.as_str(),
            "core/row" | "core/column" | "core/stack"
        ) {
            leaf(n, html)?;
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
        )?;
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
    Ok(())
}

use super::super::escape_html as esc;
use super::{ProductView, render_product_gallery_html};
use opendash_core::builder::BlockNode;

#[allow(clippy::too_many_arguments)]
pub(super) fn render(
    state: &BuilderRenderContext,
    scope: &str,
    card: &BlockNode,
    p: &ProductView,
    vi: bool,
    preview: bool,
    in_collection: bool,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    let Some(variant) = p
        .variants
        .iter()
        .find(|v| v.is_default)
        .or_else(|| p.variants.first())
    else {
        return Ok(String::new());
    };
    let props = commerce_props(state, card);
    let (mut card_cls, has_bg) = box_surface_classes(props, "bordered", "lg", true);
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &card.block_id, props);
    card_cls.extend(pad_cls);
    let extra_cls = if card_cls.is_empty() {
        String::new()
    } else {
        format!(" {}", card_cls.join(" "))
    };
    let scope_attr = if in_collection {
        format!(
            " data-od-node-scope=\"{}\"",
            esc(&loop_node_scope(scope, None, &card.id))
        )
    } else {
        String::new()
    };
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let bg_attr = if has_bg {
        " style=\"background-color:var(--od-box-bg);\""
    } else {
        ""
    };
    let mut html = format!(
        "<article class=\"od-product-card{extra_cls}\" data-od-product-context data-entry-id=\"{}\"{scope_attr}{pad_attr}{bg_attr}><form method=\"post\" action=\"/api/public/commerce/cart/items\">",
        p.entry_id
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
        return Ok(String::new());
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
            let static_fields = || {
                state
                    .declared_blocks
                    .get(&n.block_id)
                    .map(|d| d.schema.schema.fields.as_slice())
                    .unwrap_or(&[])
            };
            match n.block_id.as_str() {
                "core/heading" => {
                    let frag = render_heading(n, static_fields());
                    html.push_str(&inject_node_scope(frag, &loop_node_scope(scope, None, &n.id)));
                }
                "core/text" => {
                    let frag = render_text(
                        n,
                        static_fields(),
                        &state.hydration_media,
                        preview,
                        state.allow_unfiltered_html,
                        budget,
                    )?;
                    html.push_str(&inject_node_scope(frag, &loop_node_scope(scope, None, &n.id)));
                }
                "core/divider" => {
                    let frag = render_divider(n, static_fields());
                    html.push_str(&inject_node_scope(frag, &loop_node_scope(scope, None, &n.id)));
                }
                "core/spacer" => {
                    html.push_str(&inject_node_scope(
                        render_spacer_html().to_owned(),
                        &loop_node_scope(scope, None, &n.id),
                    ));
                }
                "core/icon" => {
                    let frag = render_icon(n, static_fields(), preview, budget)?;
                    html.push_str(&inject_node_scope(frag, &loop_node_scope(scope, None, &n.id)));
                }
                "core/product-field" => {
                    let fallback = text("fallback");
                    let safe = |s: &&str| {
                        crate::template_sec::validate_safe_url(s).is_ok() && !s.is_empty()
                    };
                    match n.props.get("source").and_then(|v| v.as_str()).unwrap_or("title") {
                        "title" => html.push_str(&esc(&p.title)),
                        "price" => html.push_str(&format!(
                            "<span data-od-card-price>{}</span>",
                            esc(&variant.price_formatted)
                        )),
                        "stock" => html.push_str(&format!(
                            r#"<span aria-live="polite" data-od-card-stock data-off="{}" data-on="{}">{}</span>"#,
                            stock[0], stock[1], stock[variant.in_stock as usize]
                        )),
                        "url" => {
                            if let Some(url) = p.url.as_deref().filter(safe) {
                                html.push_str(&format!(
                                    r#"<a href="{}">{}</a>"#,
                                    esc(url),
                                    esc(&p.title)
                                ));
                            } else {
                                html.push_str(&fallback);
                            }
                        }
                        "image" => {
                            if let Some(url) = p
                                .thumbnail_url
                                .as_deref()
                                .or(variant.image_url.as_deref())
                                .filter(safe)
                            {
                                html.push_str(&format!(
                                    r#"<img data-od-card-image src="{}" alt="{}">"#,
                                    esc(url),
                                    esc(&p.title)
                                ));
                            } else {
                                html.push_str(&fallback);
                            }
                        }
                        "attribute" => {
                            let key = text("attribute");
                            let values = p
                                .variants
                                .iter()
                                .map(|v| {
                                    let attrs = &state.commerce.public_attributes;
                                    let value = attrs
                                        .get(&(p.entry_id, v.id, key.clone()))
                                        .or_else(|| attrs.get(&(p.entry_id, 0, key.clone())))
                                        .map(|l| l.join(", "))
                                        .unwrap_or_else(|| {
                                            n.props
                                                .get("fallback")
                                                .and_then(|x| x.as_str())
                                                .unwrap_or("")
                                                .to_owned()
                                        });
                                    (v.id.to_string(), value)
                                })
                                .collect::<std::collections::BTreeMap<_, _>>();
                            html.push_str(&format!(
                                r#"<span data-od-field-values="{}">{}</span>"#,
                                esc(&serde_json::to_string(&values).unwrap_or_default()),
                                esc(&values[&variant.id.to_string()])
                            ));
                        }
                        _ => {}
                    }
                }
                "core/entry-title" => html.push_str(&format!(
                    "<h3 class=\"font-semibold text-base leading-snug\"><a href=\"{}\" class=\"hover:underline\">{}</a></h3>",
                    esc(p.url.as_deref().unwrap_or("#")),
                    esc(&p.title)
                )),
                "core/entry-featured-image" => {
                    if let Some(url) = &p.thumbnail_url {
                        html.push_str(&format!(
                            "<img class=\"w-full h-full object-cover rounded\" data-od-card-image src=\"{}\" alt=\"{}\">",
                            esc(url),
                            esc(&p.title)
                        ));
                    }
                }
                "core/product-gallery" => html.push_str(&render_product_gallery_html(p, true)),
                "core/product-price" => html.push_str(&ctrl::render_price(state, n, p, variant)),
                "core/product-stock" => html.push_str(&ctrl::render_stock(state, n, variant, stock)),
                "core/product-rating" => html.push_str(&ctrl::render_rating(state, n, p)),
                "core/product-attributes" => {
                    html.push_str(&ctrl::render_attributes(state, n, p, preview, vi));
                }
                "core/product-variants" => {
                    has_picker = true;
                    html.push_str(&ctrl::render_variants(state, n, p, variant, stock, vi));
                }
                "core/product-quantity" => {
                    has_qty = true;
                    html.push_str(&ctrl::render_quantity(state, n, variant, vi));
                }
                "core/product-add-to-cart" => html.push_str(&ctrl::render_add_to_cart(
                    state, n, p, variant, can_choose, preview, vi,
                )),
                "core/badge" => html.push_str(&format!(
                    "<span class=\"od-status-badge border border-od-border bg-od-surface-alt\">{}</span>",
                    text("text")
                )),
                _ => {}
            }
            Ok(())
        },
    )?;
    if !has_picker {
        if p.variants.len() == 1 && variant.in_stock {
            html.push_str(&format!(
                "<input type=\"hidden\" name=\"variant_id\" value=\"{}\">",
                variant.id
            ));
        } else {
            html.push_str(&format!(
                "<a class=\"text-sm font-medium underline\" href=\"{}\">{}</a>",
                esc(p.url.as_deref().unwrap_or("#")),
                esc(&p.title)
            ));
        }
    }
    if !has_qty {
        html.push_str("<input type=\"hidden\" name=\"qty\" value=\"1\">");
    }
    html.push_str("<output class=\"text-xs\" aria-live=\"polite\"></output></form></article>");
    Ok(wrap_margin_if_needed(&mar_cls, mar_fb, html))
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

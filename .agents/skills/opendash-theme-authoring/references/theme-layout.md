# Commerce layout

Resolve the active site catalog with MCP `list_blocks` and `get_block_schema` before writing a Builder document. Use the returned field names and allowed parents. Older binaries may lack product templates. Each list or related block accepts one product-card template. A standalone card needs its own product target. Inside a template the current item wins.

| Core block | Context | Controls consumed here | Limits |
|---|---|---|---|
| row | Page or product-card | layout_mode, columns, gap, v_align, h_align, equal_rows, reverse_mobile, stack_below, padding, margin | Use columns as children. Explicit columns select equal widths unless layout_mode says grid_12. |
| column | row | span, row_span, order, text_align, v_align, sticky, sticky_offset, z_index, surface, radius, padding, margin | span uses a 12-track parent. Use a stack inside for gap. |
| stack | Page or product-card | direction, wrap, align, justify, gap, max_width, center_box, surface, radius, z_index, padding, margin | Flex, not a column grid |
| card | General page | media_position, image, icon, surface, align, card_link | No product context |
| product-card | Standalone, product-list or related-products | Product target and child layout | One form, at most one quantity and one variant picker. No nested card. |
| product-list | Page | layout, columns, gap, padding, margin, carousel controls | aspect_ratio and card_surface style default cards only |
| related-products | Product | columns, gap, limit, padding, margin | Grid with default or custom card |
| product-gallery | Product or product-card | Product media, thumbnails enabled inside card | Inside card uses the current product. No local ratio control there. |
| product-price | Inside card | label and current variant price | No typography override |
| product-add-to-cart | Inside card | button_label, sticky_mobile | Form owned by card |

Use theme typography and hover rules where no local field exists. Do not send custom style properties. For a vertical card put image, title, price and button inside a stack with direction column. For a horizontal card use a grid_12 row with two columns of span 5 and 7, image on the left and the same inner stack on the right. Keep the picker and quantity in that stack for variable products.

Old rows with no layout retain two columns from md. Old stacks and columns retain their vertical gap. Label alone preserves this behavior. Explicit spacing including zero activates native layout, as does a child span on a row.

## Site design and local fields

Use GET /api/v1/design-tokens with site:read. Preserve the returned tokens object, edit only the target key and PUT the complete {"tokens": …} object with design:write and If-Match set to the quoted version such as "v3". On conflict reload and reconcile. HTTP MCP update_design_tokens accepts version and tokens, send both. Do not assume support in stdio. Remove only the desired keys to reset. Sending an empty object for tokens clears the whole override. These values follow the site across theme changes. Locale-specific theme options are separate.

| Keys | CSS variables | Effect |
|---|---|---|
| colors.primary, primary-text | --od-color-primary, --od-color-primary-text | CTA background, focus ring and CTA text through --od-token-color-* aliases |
| colors.surface, text | --od-color-surface, --od-color-text | Card background and text |
| fonts.body, heading | --od-font-body, --od-font-heading | Card, controls and headings |
| radii.card, button, input | --od-radius-card, --od-radius-button, --od-radius-input | Card, CTA, select and quantity |
| shadows.card | --od-shadow-card | Card shadow unless overridden by a surface class |
| spacing.card-gap | --od-spacing-card-gap | Vertical spacing between direct form children. Use 0 or a non-negative length such as 12px or 0.75rem. |

Keep explicit local fields, including zero or values equal to defaults. For example a nested stack gap stays independent of the outer form gap. Site keys take precedence over theme keys, then existing component defaults. A theme switch does not reset site keys. Never copy resolved defaults back into a sparse document.

## Responsive tracks

For product-list, related-products and the category grid use this props fragment.

```json
{"columns":{"desktop":5,"tablet":3,"mobile":2},"gap":{"desktop":24,"tablet":16,"mobile":12}}
```

Desktop starts at 1024px and tablet at 768px. Slider now uses mobile settings at 480–767px too. Row scrolls on mobile and displays one row at larger sizes. Slider stays scrollable. Gaps cascade desktop → tablet → mobile, including zero. Scalar gap applies everywhere. A scalar column count d means d / min(d,2) / 1. An object missing tablet inherits desktop and missing mobile means one column. Preserve sparse values on reads and writes. Theme CSS can still use --od-grid-gap for the desktop value.

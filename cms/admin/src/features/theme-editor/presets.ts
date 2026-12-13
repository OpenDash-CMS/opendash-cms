import { commerceDocument } from './commerceLayouts.ts';
import type { NewFilePreset } from './ThemeFileTree.tsx';

export interface PresetFileEntry {
  path: string;
  content: string;
}

/** Build starter file contents when creating a new theme file from an editor preset. */
export function buildPresetFiles(
  preset: NewFilePreset,
  slug: string,
  themeId: string,
): PresetFileEntry[] {
  if (preset === 'commerce') return [{ path: `templates/commerce/${slug}.json`, content: commerceDocument(slug) }];
  const layoutShell =
    `<!doctype html>\n<html>\n<head>\n  <meta charset="utf-8">\n  <meta name="viewport" content="width=device-width,initial-scale=1">\n  {{ od_head() }}\n</head>\n<body>\n  <main>\n<!-- od:layout {"key":"main"} -->\n<!-- od:core/section {"id":"section-layout-content","props":{"tag":"section","content_width":"full"},"meta":{"class_name":"od-route-section","name":"Layout Content"}} -->\n<!-- od:core/row {"id":"row-layout-content-row","props":{"columns":1,"gap":0},"meta":{"class_name":"od-template-row"}} -->\n<!-- od:core/column {"id":"column-layout-content-column","props":{"span":12}} -->\n<!-- od:core/entry-content {"id":"element-entry-content","props":{"prose_style":"none"},"meta":{"class_name":"od-route-content"}} /-->\n<!-- /od:core/column -->\n<!-- /od:core/row -->\n<!-- /od:core/section -->\n<!-- /od:layout -->\n  </main>\n  {{ od_footer() }}\n</body>\n</html>\n`;
  switch (preset) {
    case 'page':
      return [{ path: `page-${slug}.html`, content: layoutShell }];
    case 'single':
      return [{ path: `single-${slug}.html`, content: layoutShell }];
    case 'part':
      return [{ path: `template-part/${slug}.html`, content: `<section class="od-part-${slug}">\n  <h2>{{ site.title }}</h2>\n</section>\n` }];
    case 'partial':
      return [{ path: `partials/${slug}.html`, content: `<div class="partial-${slug}">\n  <!-- partial -->\n</div>\n` }];
    case 'asset_css':
      return [{ path: `assets/${slug}.css`, content: `/* Theme styles: ${slug} */\n` }];
    case 'block': {
      const schema = {
        schema_version: 1,
        id: `${themeId}/${slug}`,
        title: slug,
        category: 'content',
        render: 'render.html',
        fields: [{ key: 'heading', type: 'text', label: 'Heading' }],
      };
      return [
        { path: `blocks/${slug}/block.json`, content: `${JSON.stringify(schema, null, 2)}\n` },
        { path: `blocks/${slug}/render.html`, content: `<section class="block-${slug}">\n  <h3>{{ heading }}</h3>\n</section>\n` },
      ];
    }
  }
}

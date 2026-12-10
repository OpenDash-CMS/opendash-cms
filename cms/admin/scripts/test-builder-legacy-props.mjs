import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const { outputFiles: [{ text }] } = await build({
  entryPoints: [fileURLToPath(new URL('../src/builder/document/legacy_props.ts', import.meta.url))],
  bundle: true,
  write: false,
  platform: 'node',
  format: 'esm',
  target: 'es2022',
});

const {
  ENTRY_CARD_DISPLAY_KEYS,
  normalizeLegacyBlockProps,
  pruneEmptyFieldSetAccordions,
} = await import('data:text/javascript;base64,' + Buffer.from(text).toString('base64'));

test('normalizeLegacyBlockProps migrates Wave 1 props idempotently', () => {
  const listProps = normalizeLegacyBlockProps('core/list', {
    page_size: 12,
    entry_ids: [4, 9],
    term_id: '7',
    show_pagination: false,
    columns: '3',
    gap: '24',
  });
  assert.deepEqual(listProps, {
    limit: 12,
    include_ids: [4, 9],
    term_ids: [7],
    pagination_mode: 'none',
    columns: 3,
    gap: 24,
  });
  assert.deepEqual(normalizeLegacyBlockProps('core/list', listProps), listProps);

  assert.deepEqual(normalizeLegacyBlockProps('core/loop-item', { surface_style: 'unstyled' }), {
    surface: 'none',
  });

  assert.deepEqual(
    normalizeLegacyBlockProps('core/product-grid', { columns: '4', aspect_ratio: 'portrait' }),
    { columns: 4, aspect_ratio: '3_4' },
  );

  assert.deepEqual(normalizeLegacyBlockProps('core/product-gallery', { product_id: 0, aspect_ratio: 'square' }), {
    aspect_ratio: '1_1',
    source_mode: 'current',
  });

  assert.deepEqual(normalizeLegacyBlockProps('core/product-buy-box', { product_id: 42 }), {
    product_id: 42,
    source_mode: 'specific',
  });

  assert.deepEqual(normalizeLegacyBlockProps('core/product-reviews', { title: 'Reviews', product_id: null }), {
    heading: 'Reviews',
    source_mode: 'current',
  });
});

test('normalizeLegacyBlockProps handles Wave 2 responsive maps, landscape split, and card precedence', () => {
  const sliderProps = normalizeLegacyBlockProps('core/slider', {
    slides_per_view: { desktop: '5', mobile: '2' },
    gap: '16',
    autoplay_seconds: '5',
  });
  assert.deepEqual(sliderProps, {
    slides_per_view: { desktop: 5, mobile: 2 },
    gap: 16,
    autoplay_seconds: 5,
  });
  assert.deepEqual(normalizeLegacyBlockProps('core/slider', sliderProps), sliderProps);

  const galleryProps = normalizeLegacyBlockProps('core/gallery', {
    columns: { desktop: '4', tablet: '2' },
    gap: '24',
    aspect_ratio: 'landscape',
  });
  assert.deepEqual(galleryProps, {
    columns: { desktop: 4, tablet: 2 },
    gap: 24,
    aspect_ratio: '16_9',
  });
  assert.deepEqual(normalizeLegacyBlockProps('core/product-list', { aspect_ratio: 'landscape' }), {
    aspect_ratio: '4_3',
  });

  const outlineCard = normalizeLegacyBlockProps('core/card', {
    surface_style: 'flat',
    tone: 'outline',
    media_ratio: 'landscape',
    icon: { name: 'sparkles' },
  });
  assert.deepEqual(outlineCard, {
    tone: 'default',
    surface: 'bordered',
    bg_color: 'transparent',
    aspect_ratio: '16_9',
    icon: 'sparkles',
  });
  assert.deepEqual(normalizeLegacyBlockProps('core/card', outlineCard), outlineCard);

  assert.deepEqual(
    normalizeLegacyBlockProps('core/card', { surface_style: 'elevated', tone: 'ghost' }),
    { tone: 'default', surface: 'none' },
  );
});

test('normalizeLegacyBlockProps respects synthetic schemas missing target fields', () => {
  const minimalSchema = {
    schema_version: 1,
    id: 'core/list',
    title: 'List',
    category: 'content',
    render: 'native',
    fields: [{ type: 'select', key: 'type_key', label: 'Type' }],
  };
  const out = normalizeLegacyBlockProps('core/list', { term_id: 5, page_size: 8 }, minimalSchema);
  assert.deepEqual(out, { term_id: 5, page_size: 8 });
});

test('pruneEmptyFieldSetAccordions structurally removes empty entry card accordion and keeps spacing', () => {
  const fields = [
    { type: 'tab', key: 'tab_style', label: 'Style' },
    { type: 'radio_buttons', key: 'layout', label: 'Layout' },
    { type: 'accordion', key: 'od_fs_acc_0', label: 'Entry Card Display' },
    { type: 'boolean', key: 'show_image', label: 'Show Image' },
    { type: 'select', key: 'aspect_ratio', label: 'Aspect Ratio' },
    { type: 'accordion', key: 'od_fs_end_0', label: '', endpoint: true },
    { type: 'accordion', key: 'od_fs_acc_1', label: 'Spacing' },
    { type: 'spacing', key: 'padding', label: 'Padding' },
    { type: 'accordion', key: 'od_fs_end_1', label: '', endpoint: true },
  ];
  const pruned = pruneEmptyFieldSetAccordions(fields.filter(f => !ENTRY_CARD_DISPLAY_KEYS.has(f.key)));
  assert.deepEqual(pruned.map(f => f.key), ['tab_style', 'layout', 'od_fs_acc_1', 'padding', 'od_fs_end_1']);
});

test('normalizeLegacyBlockProps migrates Wave 3 heading base->md and archive-pagination style->pagination_mode', () => {
  assert.deepEqual(normalizeLegacyBlockProps('core/heading', { size: 'base', level: 'h2' }), {
    size: 'md',
    level: 'h2',
  });
  const entryTitle = normalizeLegacyBlockProps('core/entry-title', {
    size: { desktop: 'base', tablet: 'lg', mobile: 'base' },
  });
  assert.deepEqual(entryTitle, { size: { desktop: 'md', tablet: 'lg', mobile: 'md' } });
  assert.deepEqual(normalizeLegacyBlockProps('core/entry-title', entryTitle), entryTitle);

  assert.deepEqual(normalizeLegacyBlockProps('core/text', { font_size: 'base', size: 'base' }), {
    font_size: 'base',
    size: 'base',
  });

  const pag = normalizeLegacyBlockProps('core/archive-pagination', { style: 'compact', appearance: 'plain' });
  assert.deepEqual(pag, { pagination_mode: 'compact', appearance: 'plain' });
  assert.deepEqual(normalizeLegacyBlockProps('core/archive-pagination', pag), pag);

  assert.deepEqual(
    normalizeLegacyBlockProps('core/archive-pagination', { style: 'prev_next', pagination_mode: 'numbers' }),
    { pagination_mode: 'numbers' },
  );
});

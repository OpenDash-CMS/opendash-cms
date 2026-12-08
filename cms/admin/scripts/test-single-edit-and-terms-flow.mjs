import assert from 'node:assert/strict';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const adminSrc = path.resolve(scriptDir, '../src');

const reactStubPlugin = {
  name: 'react-stub',
  setup(b) {
    b.onResolve({ filter: /^react(?:-dom.*)?$|^react\/jsx-runtime$/ }, args => ({
      path: args.path,
      namespace: 'react-stub',
    }));
    b.onLoad({ filter: /.*/, namespace: 'react-stub' }, () => ({
      contents: `
        const noop = () => null;
        export const Fragment = 'Fragment';
        export const forwardRef = (fn) => fn;
        export const memo = (fn) => fn;
        export const createElement = noop;
        export const createPortal = (node) => node;
        export const createContext = (d) => ({ Provider: noop, _currentValue: d });
        export const useContext = (ctx) => ctx?._currentValue;
        export const useState = (init) => [typeof init === 'function' ? init() : init, noop];
        export const useEffect = noop;
        export const useLayoutEffect = noop;
        export const useMemo = (fn) => fn();
        export const useCallback = (fn) => fn;
        export const useRef = (val) => ({ current: val });
        export const useId = () => 'id-stub';
        export const jsx = noop;
        export const jsxs = noop;
        export const jsxDEV = noop;
        export default { Fragment, forwardRef, memo, createElement, createContext, useContext, useState, useEffect, useMemo, useCallback, useRef, useId };
      `,
      loader: 'js',
    }));
  },
};

async function bundleFile(relPath) {
  const out = await build({
    entryPoints: [path.join(adminSrc, relPath)],
    bundle: true,
    write: false,
    format: 'esm',
    platform: 'neutral',
    mainFields: ['module', 'main'],
    plugins: [reactStubPlugin],
  });
  const code = out.outputFiles[0].text;
  return import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);
}

const dirtySummaryMod = await bundleFile('features/editor/singleEditDirtySummary.ts');
const publishBoxMod = await bundleFile('features/editor/PublishBoxPanel.tsx');
const quickEditMod = await bundleFile('features/content/QuickEditForm.tsx');
const checklistMod = await bundleFile('features/content/QuickEditTaxonomyChecklist.tsx');
const humanDiffMod = await bundleFile('features/revisions/revisionHumanDiff.ts');

test('summarizeDirtySectionKeys & cloneEditorDraftPayload track deep section divergence accurately', () => {
  const baseline = dirtySummaryMod.buildNewEntryBaseline('draft_publish');
  const draft = dirtySummaryMod.cloneEditorDraftPayload(baseline);
  assert.notEqual(draft, baseline);
  assert.notEqual(draft.seo, baseline.seo);
  assert.deepEqual(
    dirtySummaryMod.summarizeDirtySectionKeys({
      baseline,
      draft,
      themeKeyDirty: false,
      metaboxDirty: false,
      mixedSourceDirty: false,
    }),
    [],
  );

  draft.title = 'Updated';
  draft.values = { body: '<p>Hi</p>', subtitle: 'Sub' };
  draft.term_ids = [10];
  draft.seo.title = 'SEO';
  draft.custom_path = '/promo';
  draft.parent_id = 3;
  const dirtyInput = {
    baseline,
    draft,
    themeKeyDirty: true,
    metaboxDirty: true,
    mixedSourceDirty: true,
  };
  assert.deepEqual(dirtySummaryMod.summarizeDirtySectionKeys(dirtyInput), [
    'title_slug',
    'body',
    'mixed_html',
    'content_fields',
    'taxonomies',
    'seo',
    'route',
    'attributes',
    'template',
    'metabox',
  ]);
  assert.equal(dirtySummaryMod.summarizeDirtySections(dirtyInput).includes('Title & slug'), true);

  draft.values.body = '<p>Changed after clone</p>';
  assert.equal(baseline.values.body, undefined);
});

test('resolvePublishBoxActionState handles draft_publish and immediate policy matrix', () => {
  const { resolvePublishBoxActionState } = publishBoxMod;

  const newDraft = resolvePublishBoxActionState({
    entryId: null,
    isDraftPublish: true,
    persistedStatus: 'draft',
    pendingStatus: 'draft',
  });
  assert.equal(newDraft.showSaveDraft, true);
  assert.equal(newDraft.primaryLabel, 'Publish');
  assert.equal(newDraft.primaryIntent, 'published');

  const unpublishPending = resolvePublishBoxActionState({
    entryId: 12,
    isDraftPublish: true,
    persistedStatus: 'published',
    pendingStatus: 'draft',
  });
  assert.equal(unpublishPending.showSaveDraft, false);
  assert.equal(unpublishPending.primaryLabel, 'Save draft');
  assert.equal(unpublishPending.primaryIntent, 'draft');

  const publishedUpdate = resolvePublishBoxActionState({
    entryId: 12,
    isDraftPublish: true,
    persistedStatus: 'published',
    pendingStatus: 'published',
  });
  assert.equal(publishedUpdate.showSaveDraft, false);
  assert.equal(publishedUpdate.primaryLabel, 'Update');

  const immediateCreate = resolvePublishBoxActionState({
    entryId: null,
    isDraftPublish: false,
    persistedStatus: 'published',
    pendingStatus: 'published',
  });
  assert.equal(immediateCreate.showSaveDraft, false);
  assert.equal(immediateCreate.primaryLabel, 'Publish now');
  assert.equal(immediateCreate.primaryIntent, undefined);

  const immediateEdit = resolvePublishBoxActionState({
    entryId: 9,
    isDraftPublish: false,
    persistedStatus: 'published',
    pendingStatus: 'published',
  });
  assert.equal(immediateEdit.primaryLabel, 'Save changes');
  assert.equal(immediateEdit.primaryIntent, undefined);
});

test('filterQuickEditParentCandidates excludes self and transitive descendants', () => {
  const entries = [
    { id: 1, parent_id: null },
    { id: 2, parent_id: 1 },
    { id: 3, parent_id: 2 },
    { id: 4, parent_id: 3 },
    { id: 5, parent_id: 1 },
    { id: 6, parent_id: null },
  ];
  const idsFor2 = quickEditMod.filterQuickEditParentCandidates(entries, 2).map(e => e.id);
  assert.deepEqual(idsFor2, [1, 5, 6]);
  const idsFor1 = quickEditMod.filterQuickEditParentCandidates(entries, 1).map(e => e.id);
  assert.deepEqual(idsFor1, [6]);
});

test('computeQuickEditTaxonomyPatch emits minimal single or multi replace payload', () => {
  const { computeQuickEditTaxonomyPatch } = checklistMod;
  assert.deepEqual(
    computeQuickEditTaxonomyPatch({ category: [2, 1], tag: [5] }, { category: [1, 2], tag: [5] }),
    {},
  );
  assert.deepEqual(
    computeQuickEditTaxonomyPatch({ category: [1], tag: [5] }, { category: [1], tag: [6, 5] }),
    { taxonomy: { key: 'tag', operation: 'replace', term_ids: [5, 6] } },
  );
  assert.deepEqual(
    computeQuickEditTaxonomyPatch({ category: [1], tag: [5] }, { category: [], tag: [5, 7] }),
    {
      taxonomies: [
        { key: 'category', operation: 'replace', term_ids: [] },
        { key: 'tag', operation: 'replace', term_ids: [5, 7] },
      ],
    },
  );
});

test('revisionHumanDiff strips markers, humanizes builder AST/scalars, and normalizes hunks', () => {
  const {
    stripHtmlAndBlockMarkers,
    humanizeBuilderValue,
    formatHumanDiffFieldLabel,
    formatHumanRevisionScalar,
    normalizeHumanDiffLines,
  } = humanDiffMod;

  assert.equal(
    stripHtmlAndBlockMarkers('<!-- od:block {"id":"b1"} --><h2>Hello &amp; Welcome</h2><!-- /od:block -->'),
    'Hello & Welcome',
  );
  const ast = {
    schema_version: 1,
    blocks: [
      {
        id: 'sec-1',
        block_id: 'core/section',
        props: {},
        children: [{ id: 'p-1', block_id: 'core/text', props: { content: '<p>Launch copy</p>' } }],
      },
    ],
  };
  assert.match(humanizeBuilderValue(ast), /section.*text — Launch copy/);
  assert.equal(formatHumanDiffFieldLabel('noindex'), 'Hide from search engines (noindex)');
  assert.equal(formatHumanDiffFieldLabel('seo_description', 'SEO Description'), 'SEO Description');
  assert.equal(formatHumanRevisionScalar('builder'), 'Visual Studio');
  assert.equal(formatHumanRevisionScalar('editor'), 'Content Editor');
  assert.equal(formatHumanRevisionScalar(null), '(empty)');

  const normalized = normalizeHumanDiffLines({
    format: 'line_diff',
    hunks: [
      {
        old_start: 1,
        old_lines: 3,
        new_start: 1,
        new_lines: 3,
        lines: [
          { kind: 'context', text: '<!-- od:block -->' },
          { kind: 'remove', text: '<p>Old text</p>' },
          { kind: 'add', text: '<p>New &amp; clean</p>' },
        ],
      },
    ],
  });
  assert.equal(normalized.hunks.length, 1);
  assert.deepEqual(
    normalized.hunks[0].lines.map(l => ({ kind: l.kind, text: l.text })),
    [
      { kind: 'remove', text: 'Old text' },
      { kind: 'add', text: 'New & clean' },
    ],
  );
});

import assert from 'node:assert/strict';
import test from 'node:test';
import { readFile } from 'node:fs/promises';
import { transform } from 'esbuild';
const { code } = await transform(await readFile(new URL('../src/features/editor/seoDraft.ts', import.meta.url), 'utf8'), { loader: 'ts', format: 'esm' });
const { reconcileSeoAcceptance, seoAuthoringForSave } = await import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);
const acceptance = { id: 'proposal', version: 1, selected_fields: ['title', 'focus_keywords'], base_context_digest: 'digest' };
const draft = { seo: { title: 'Proposed', description: 'Local description', noindex: false }, seo_authoring: { focus_keywords: ['CMS'], robots: { nofollow: true } }, seo_proposal_acceptance: acceptance };
test('editing an accepted field removes only that field and keeps other local changes', () => {
  const next = reconcileSeoAcceptance(draft, { seo: { ...draft.seo, title: 'Manual change' } });
  assert.deepEqual(next.selected_fields, ['focus_keywords']); assert.equal(next.id, 'proposal');
});
test('editing all selected fields leaves no acceptance instruction', () => {
  assert.equal(reconcileSeoAcceptance(draft, { seo: { ...draft.seo, title: 'Manual' }, seo_authoring: { ...draft.seo_authoring, focus_keywords: ['Changed'] } }), undefined);
});
test('unselected description changes do not discard staged title/keywords', () => {
  assert.deepEqual(reconcileSeoAcceptance(draft, { seo: { ...draft.seo, description: 'New local description' } }), acceptance);
});
test('staging a new proposal replaces the prior reference explicitly', () => {
  const next = { ...acceptance, id: 'new', selected_fields: ['description'] };
  assert.deepEqual(reconcileSeoAcceptance(draft, { seo_proposal_acceptance: next }), next);
});
test('legacy drafts omit authoring; current drafts save local authoring and acceptance only', () => {
  assert.deepEqual(seoAuthoringForSave({ seo: draft.seo }), {});
  assert.deepEqual(seoAuthoringForSave(draft), { seo_authoring: draft.seo_authoring, seo_proposal_acceptance: acceptance });
});

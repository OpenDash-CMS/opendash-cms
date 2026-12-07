import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { build } from 'esbuild';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

const adminSrcDir = fileURLToPath(new URL('../src', import.meta.url));

const result = await build({
  stdin: {
    contents: `export { AdminLinkButton } from './components/AdminPrimitives.tsx';`,
    resolveDir: adminSrcDir,
    loader: 'tsx',
  },
  bundle: true,
  write: false,
  platform: 'node',
  format: 'cjs',
  external: ['react', 'react/jsx-runtime'],
});

const moduleObj = { exports: {} };
new Function('require', 'module', 'exports', result.outputFiles[0].text)(
  createRequire(import.meta.url),
  moduleObj,
  moduleObj.exports,
);

const { AdminLinkButton } = moduleObj.exports;
const renderLink = (props) => renderToStaticMarkup(React.createElement(AdminLinkButton, props));

test('AdminLinkButton defaults to type=button, enforces focus/disabled classes, and preserves ARIA attributes', () => {
  const html = renderLink({
    disabled: true,
    title: 'Assigned in Reading Settings',
    'data-testid': 'entry-trash-btn-7',
    'aria-expanded': true,
    children: 'Move to Trash',
  });
  assert.match(html, /type="button"/);
  assert.match(html, /disabled=""/);
  assert.match(html, /focus-visible:outline-od-accent/);
  assert.match(html, /disabled:cursor-not-allowed/);
  assert.match(html, /title="Assigned in Reading Settings"/);
  assert.match(html, /data-testid="entry-trash-btn-7"/);
  assert.match(html, /aria-expanded="true"/);
});

test('AdminLinkButton applies Style A classes across all 5 tones', () => {
  const expectedByTone = {
    accent: 'text-od-accent',
    muted: 'text-zinc-700',
    strong: 'text-zinc-950',
    danger: 'text-rose-600',
    unstyled: 'custom-sort-btn',
  };
  for (const [tone, token] of Object.entries(expectedByTone)) {
    const html = renderLink({
      tone,
      className: tone === 'unstyled' ? 'custom-sort-btn' : undefined,
      children: `tone-${tone}`,
    });
    assert.ok(html.includes(token), `expected ${token} for tone=${tone}, got: ${html}`);
    assert.ok(html.includes('focus-visible:outline-od-accent'));
  }
});

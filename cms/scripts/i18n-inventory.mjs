/** Deterministic syntax inventory; exceptions bind exact source, never directories. */
import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';

export const identity = (file, kind, source, ordinal = 0) => createHash('sha256').update(JSON.stringify([file, kind, source, ordinal])).digest('hex').slice(0, 24);
export function parsePo(text) {
  const entries = new Map(); let item = {}, active;
  function flush() {
    if (item.msgid !== undefined) {
      const key = JSON.stringify([item.msgctxt ?? null, item.msgid]);
      if (entries.has(key)) throw Error(`Duplicate PO identity ${key}`);
      entries.set(key, item);
    }
    item = {}; active = undefined;
  }
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim()) { flush(); continue; }
    if (line.startsWith('#') && item.msgid !== undefined && Object.keys(item).some(key => key.startsWith('msgstr'))) flush();
    if (line.startsWith('#~')) continue;
    if (line.startsWith('#,')) { item.fuzzy ||= /\bfuzzy\b/.test(line); continue; }
    if (line.startsWith('#')) continue;
    const m = /^(msgctxt|msgid_plural|msgid|msgstr(?:\[\d+\])?)\s+(".*")$/.exec(line);
    if (m) {
      if (['msgid', 'msgctxt'].includes(m[1]) && item.msgid !== undefined) flush();
      active = m[1]; item[active] = JSON.parse(m[2]);
    }
    else if (line.startsWith('"') && active) item[active] += JSON.parse(line);
    else throw Error(`Malformed PO line ${line}`);
  }
  flush(); return entries;
}
export const placeholders = text => [...text.matchAll(/\{\{\s*[\w.]+\s*\}\}|\{\d+\}|%(?:\d+\$)?[sdf]|\{[a-zA-Z_]\w*\}/g)].map(m => m[0]).sort();
export function files(dir, accept) {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap(e => {
    if (['node_modules', 'target', 'dist', '.git', 'languages', 'references'].includes(e.name)) return [];
    const file = path.join(dir, e.name);
    return e.isDirectory() ? files(file, accept) : accept(file) ? [file] : [];
  }).sort();
}
const attrs = new Set(['label', 'title', 'placeholder', 'aria-label', 'alt', 'description', 'help', 'emptyText', 'loadingText', 'confirmText']);
const meta = new Set([...attrs, 'singular_label', 'help_text', 'instructions', 'on_label', 'off_label', 'button_label', 'confirm_message']);
const authored = new Set(['default', 'defaults', 'default_children', 'presets', 'props', 'values', 'data', 'rows', 'entries', 'sample', 'use_field_set', 'pick', 'omit', 'flatten', 'field_conditions', 'field_css_vars']);
export function collectCandidates(root) {
  const ts = createRequire(path.join(root, 'cms/admin/package.json'))('typescript');
  const out = [], serial = new Map();
  function add(file, kind, source, extra = {}) {
    file = path.relative(root, file).replaceAll('\\', '/');
    const key = JSON.stringify([file, kind, source]), n = serial.get(key) ?? 0; serial.set(key, n + 1);
    out.push({ id: identity(file, kind, source, n), file, kind, source, ...extra });
  }
  function domain(file) {
    for (let dir = path.dirname(file); dir.startsWith(root); dir = path.dirname(dir)) {
      for (const name of ['theme.json', 'plugin.json', 'manifest.json']) if (fs.existsSync(path.join(dir, name))) {
        const v = JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
        const domain = v.text_domain ?? v.theme_id ?? v.id;
        if (typeof domain !== 'string' || domain === 'opendash' || !/^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/.test(domain) || domain.length > 32)
          throw Error(`Unsafe extension text domain in ${path.join(dir, name)}`);
        return domain;
      }
      if (dir === root) break;
    }
    return 'opendash';
  }
  for (const file of files(path.join(root, 'cms/admin/src'), f => /\.tsx?$/.test(f))) {
    const sf = ts.createSourceFile(file, fs.readFileSync(file, 'utf8'), ts.ScriptTarget.Latest, true);
    const lit = node => node && ts.isStringLiteralLike(node) ? node.text : undefined;
    const loc = node => ({ line: sf.getLineAndCharacterOfPosition(node.getStart(sf)).line + 1 });
    const human = text => /\p{L}/u.test(text);
    function translated(node) {
      for (let p = node.parent; p; p = p.parent) {
        if (ts.isCallExpression(p) && /^(?:__|_x|_n|_nx|N__)$/.test(p.expression.getText(sf))) return true;
        if (ts.isStatement(p) || ts.isJsxElement(p)) break;
      }
      return false;
    }
    function visit(n) {
      if (ts.isCallExpression(n) && /^(?:__|_x|_n|_nx|N__)$/.test(n.expression.getText(sf))) {
        const name = n.expression.getText(sf), a = n.arguments, msgid = lit(a[0]);
        const dynamicIdentity = msgid === undefined || name === '_x' && lit(a[1]) === undefined
          || name === '_nx' && (lit(a[1]) === undefined || lit(a[3]) === undefined) || name === '_n' && lit(a[1]) === undefined;
        if (!dynamicIdentity) add(file, 'gettext', n.getText(sf), { ...loc(n), domain: 'opendash', msgid,
          context: name === '_x' ? lit(a[1]) : name === '_nx' ? lit(a[3]) : null,
          plural: ['_n', '_nx'].includes(name) ? lit(a[1]) : undefined });
        else add(file, 'dynamic-gettext', n.getText(sf), loc(n));
      }
      if (ts.isJsxText(n)) { const t = n.text.replace(/\s+/g, ' ').trim(); if (human(t)) add(file, 'jsx-text', t, loc(n)); }
      if (ts.isJsxAttribute(n) && attrs.has(n.name.getText(sf)) && n.initializer && ts.isStringLiteral(n.initializer) && human(n.initializer.text)) add(file, 'jsx-attribute', n.getText(sf), loc(n));
      if (ts.isPropertyAssignment(n) && attrs.has(n.name.getText(sf)) && ts.isStringLiteralLike(n.initializer) && !translated(n) && human(n.initializer.text)) add(file, 'metadata-literal', n.getText(sf), loc(n));
      if (ts.isStringLiteralLike(n) && !translated(n) && ts.isCallExpression(n.parent) && /(?:Error|onError|toast|notify|setStatus|setError|alert|confirm)$/.test(n.parent.expression.getText(sf)) && human(n.text)) add(file, 'message-literal', n.getText(sf), loc(n));
      if (ts.isJsxExpression(n) && n.expression && (!ts.isJsxAttribute(n.parent) || attrs.has(n.parent.name.getText(sf)))) {
        if (ts.isPropertyAccessExpression(n.expression) && /\.(?:label|title|description|message|status|reason|name)$/.test(n.expression.getText(sf))) add(file, 'metadata-sink', n.expression.getText(sf), loc(n));
        if (ts.isTemplateExpression(n.expression)) add(file, 'jsx-template', n.expression.getText(sf), loc(n));
      }
      ts.forEachChild(n, visit);
    }
    visit(sf);
  }
  for (const tree of ['cms/crates/opendash-server/src/builtin_blocks', 'cms/crates/opendash-server/src/builtin_themes', 'cms/examples', 'cms/sdk']) {
    for (const file of files(path.join(root, tree), f => /\.(json|html|js|rs)$/.test(f))) {
      const text = fs.readFileSync(file, 'utf8'), owner = domain(file);
      if (/\/(?:block|theme|plugin|manifest)\.json$/.test(file.replaceAll('\\', '/'))) {
        function visit(v, pointer = '') {
          if (!v || typeof v !== 'object') return;
          for (const [k, child] of Object.entries(v)) {
            const p = `${pointer}/${k.replaceAll('~', '~0').replaceAll('/', '~1')}`;
            if (authored.has(k)) continue;
            if (meta.has(k) && typeof child === 'string' && child.trim()) add(file, 'package-metadata', `${p}:${child}`, { domain: owner, msgid: child, context: null, pointer: p });
            else visit(child, p);
          }
        }
        visit(JSON.parse(text));
      } else for (const m of text.matchAll(/\b(__|_x)\(\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')(?:\s*,\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'))?/g)) {
        const decode = s => s[0] === '"' ? JSON.parse(s) : s.slice(1, -1).replaceAll("\\'", "'");
        add(file, 'template-gettext', m[0], { domain: m[1] === '__' && m[3] ? decode(m[3]) : owner, msgid: decode(m[2]), context: m[1] === '_x' && m[3] ? decode(m[3]) : null });
      }
    }
  }
  const tiny = path.join(root, 'cms/admin/src/i18n/tinyMceMessages.json');
  if (fs.existsSync(tiny)) for (const msgid of Object.keys(JSON.parse(fs.readFileSync(tiny, 'utf8')).messages)) add(tiny, 'finite-table', msgid, { domain: 'opendash', msgid, context: null });
  for (const file of files(path.join(root, 'cms/crates'), f => f.endsWith('.rs') && !/\/tests?\//.test(f.replaceAll('\\', '/')))) {
    const text = fs.readFileSync(file, 'utf8').replaceAll('\r\n', '\n').split(/#\[cfg\(test\)\]/)[0];
    for (const m of text.matchAll(/\bmark_msgid\(\s*("(?:[^"\\]|\\.)*")\s*\)/g)) add(file, 'rust-marker', m[0], { domain: 'opendash', msgid: JSON.parse(m[1]), context: null });
    for (const m of text.matchAll(/\bApiError::(?:bad_request|unauthorized|forbidden|not_found|conflict|unprocessable|internal|precondition_failed)\(\s*(?:format!\(\s*)?("(?:[^"\\]|\\.)*")/g)) add(file, 'rust-error', m[0], { message: JSON.parse(m[1]) });
    for (const m of text.matchAll(/\b(?:Err|L10nError::new|with_hint)\(\s*(?:format!\(\s*)?("(?:[^"\\]|\\.)*")/g)) add(file, 'rust-error', m[0], { message: JSON.parse(m[1]) });
    for (const m of text.matchAll(/\b(?:diag_err|bad_request_err|TemplateDiagnostic::new)\(\s*[^,\n]+,\s*[^,\n]+,\s*("(?:[^"\\]|\\.)*")/g)) add(file, 'rust-error', m[0], { message: JSON.parse(m[1]) });
    for (const m of text.matchAll(/\bThemeValidationError::(?:from_diag|from_summary)\(\s*("(?:[^"\\]|\\.)*")/g)) add(file, 'rust-error', m[0], { message: JSON.parse(m[1]) });
    if (/\/(?:editor_panels|effective_schema)\.rs$/.test(file.replaceAll('\\', '/'))) {
      for (const m of text.matchAll(/\b(?:core_panel|FieldSpec::new)\(\s*[^,]+,\s*[^,]+,\s*("(?:[^"\\]|\\.)*")/g)) add(file, 'unmarked-core-metadata', m[0]);
    }

  }
  const errorPath = path.join(root, 'cms/l10n/error_codes.json');
  if (fs.existsSync(errorPath)) {
    const errors = JSON.parse(fs.readFileSync(errorPath, 'utf8'));
    for (const row of errors.exact) add(errorPath, 'registered-error', row[0] + ':' + row[2], { domain: 'opendash', msgid: row[2], context: null });
    for (const row of errors.templates) {
      const msgid = row[2].map((p, i) => p + (i < row[2].length - 1 ? `{${i}}` : '')).join('');
      add(errorPath, 'registered-template', row[0] + ':' + msgid, { domain: 'opendash', msgid, context: null });
    }
  }
  return out;
}

export function rustFormatParts(text) {
  const parts = []; let buf = '';
  for (let i = 0; i < text.length;) {
    if (['{{', '}}'].includes(text.slice(i, i + 2))) { buf += text[i]; i += 2; }
    else if (text[i] === '{' && text.indexOf('}', i + 1) >= 0) { parts.push(buf); buf = ''; i = text.indexOf('}', i + 1) + 1; }
    else buf += text[i++];
  }
  parts.push(buf); return parts;
}

export function auditI18n(root) {
  const invalid = [], failures = []; let candidates, inventory;
  try { candidates = collectCandidates(root); inventory = JSON.parse(fs.readFileSync(path.join(root, 'cms/scripts/check-i18n-inventory.json'), 'utf8')); }
  catch (e) { return { invalid: [String(e)], failures: [String(e)], counts: { invalid: 1 } }; }
  const items = new Map(inventory.items.map(i => [i.id, i])), used = new Set(), catalogs = new Map();
  for (const b of inventory.catalogs) try { catalogs.set(b.domain, { pot: parsePo(fs.readFileSync(path.join(root, b.pot), 'utf8')), vi: parsePo(fs.readFileSync(path.join(root, b.vi), 'utf8')) }); } catch (e) { invalid.push(`${b.domain}: ${e}`); }
  const errors = JSON.parse(fs.readFileSync(path.join(root, 'cms/l10n/error_codes.json'), 'utf8'));
  const exact = new Set(errors.exact.flatMap(e => [e[1], e[2]]));
  for (const c of candidates) {
    if (c.msgid !== undefined) {
      const key = JSON.stringify([c.context ?? null, c.msgid]), b = catalogs.get(c.domain), p = b?.pot.get(key), v = b?.vi.get(key);
      if (!p) failures.push(`Missing POT ${c.domain}:${key} ${c.file}`);
      if (!v || v.fuzzy || !v.msgstr && !v['msgstr[0]']) failures.push(`Missing/empty/fuzzy VI ${c.domain}:${key} ${c.file}`);
      if (p && c.plural !== undefined && p.msgid_plural !== c.plural) failures.push(`Plural mismatch ${key} ${c.file}`);
      if (p && v) {
        if (v.msgid_plural) {
          const header = b.vi.get(JSON.stringify([null, '']))?.msgstr ?? '';
          const count = Number(/nplurals\s*=\s*(\d+)/.exec(header)?.[1] ?? 1);
          const indices = Object.keys(v).filter(k => /^msgstr\[\d+\]$/.test(k));
          if (indices.length !== count || Array.from({length:count}, (_, i) => v[`msgstr[${i}]`]).some(text => !text)) failures.push(`VI plural forms mismatch ${key}`);
        }
        if (p.msgid_plural !== v.msgid_plural) failures.push(`VI plural shape mismatch ${key}`);
        for (const [name, value] of Object.entries(v)) if (name.startsWith('msgstr') && value) {
          const ref = name === 'msgstr[0]' || !p.msgid_plural ? p.msgid : p.msgid_plural;
          if (JSON.stringify(placeholders(ref)) !== JSON.stringify(placeholders(value))) failures.push(`Placeholder mismatch ${key}`);
        }
      }
      continue;
    }
    if (c.kind === 'rust-error' && (!c.source.includes('format!') && exact.has(c.message) || errors.templates.some(e => {
      const parts = rustFormatParts(c.message); return [e[1], e[2]].some(expected => parts.length === expected.length && parts.every((p, i) => p === expected[i]));
    }))) continue;
    const item = items.get(c.id);
    if (!item || !item.reason || !item.consumer || !['technical', 'authored', 'opaque-provider', 'internal-only', 'typed-boundary', 'finite-table'].includes(item.disposition)) failures.push(`Unclassified ${c.kind} ${c.id} ${c.file}:${c.line ?? ''} ${c.source}`);
    else used.add(c.id);
  }
  for (const item of items.values()) if (!used.has(item.id)) failures.push(`Stale disposition ${item.id} ${item.file ?? ''}`);
  failures.push(...invalid);
  return { invalid, failures: [...new Set(failures)], counts: { candidates: candidates.length, classified: used.size, catalogs: catalogs.size, failures: new Set(failures).size }, candidates };
}

import type { FieldSpec } from './types.ts';
import { rowIds } from './rowIdentity.ts';

type Values = Record<string, unknown>;
type Source = { path: string; stable: string; parents: string[]; value: unknown };
type Index = Map<string, Source>;
type Errors = Record<string, string>;

// Map the entire submission, including other panels and conditional fields, before sending it.
function indexFields(fields: readonly FieldSpec[], values: Values) {
  const paths: Index = new Map();
  const stable: Index = new Map();
  const names = new Map<string, Source[]>();
  function walk(specs: readonly FieldSpec[], scope: Values, prefix: string, key: string, parents: string[]) {
    for (const field of specs) {
      if (['message', 'accordion', 'tab'].includes(field.type)) continue;
      const value = scope?.[field.key];
      const path = prefix + field.key;
      const id = key + field.key;
      const source = { path, stable: id, parents, value };
      paths.set(path, source);
      stable.set(id, source);
      const matches = names.get(field.key) ?? [];
      matches.push(source);
      names.set(field.key, matches);
      if (field.type === 'group') {
        walk(field.fields ?? [], value as Values, path + '.', id + '.', [...parents, id]);
      } else if (field.type === 'repeater' && Array.isArray(value)) {
        const ids = rowIds(value);
        value.forEach((row, i) => walk(field.fields ?? [], row, path + '[' + i + '].',
          id + '[' + ids[i] + '].', [...parents, id]));
      }
    }
  }
  walk(fields, values, '', '', []);
  return { paths, stable, names };
}

export function errorSnapshot(fields: readonly FieldSpec[], submitted: Values) {
  const before = indexFields(fields, submitted);
  return (errors: Errors, current: Values) => {
    const now = indexFields(fields, current);
    const messages: Errors = Object.create(null);
    const form = new Set<string>();
    function report(path: string | undefined, message: string) {
      if (path) messages[path] ??= message;
      else form.add(message);
    }
    // A complete path wins over a short alias.
    for (const [key, message] of Object.entries(errors).sort(([a], [b]) =>
      Number(b.includes('.')) - Number(a.includes('.')))) {
      const matches = before.names.get(key);
      if (matches && matches.length > 1) {
        const parent = matches[0].parents.slice().reverse().find(id =>
          now.stable.has(id) && matches.every(item => item.parents.includes(id)));
        report(parent && now.stable.get(parent)?.path, message);
        continue;
      }
      const source = before.paths.get(key) ?? matches?.[0];
      if (!source) { form.add(message); continue; }
      const target = now.stable.get(source.stable);
      if (!target) {
        const parent = source.parents.slice().reverse().find(id => now.stable.has(id));
        report(parent && now.stable.get(parent)?.path, message);
      } else if (Object.is(source.value, target.value) ||
        JSON.stringify(source.value) === JSON.stringify(target.value)) {
        report(target.path, message);
      }
    }
    return { messages, form: [...form] };
  };
}

// Keep the source text authoritative. Numeric values elsewhere in a manifest
// need not fit the precision of JavaScript's Number.
export const styleKeys = ['primary', 'primary-text', 'surface', 'text', 'button', 'card'] as const;
export type StyleKey = typeof styleKeys[number];
export type Changes = Partial<Record<StyleKey, string | null>>;
type Group = Record<string, string>;
type Tokens = { colors?: Group; radii?: Group };
type Span = { start: number; end: number; members?: Map<string, Member> };
type Member = { keyStart: number; value: Span };

function requireShape(test: unknown): asserts test {
  if (!test) throw new Error('Invalid theme manifest');
}
function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

// JSON.parse checks syntax. Walk the same grammar for offsets, rejecting
// ambiguous keys (including escaped equivalents) at every level.
function parse(text: string) {
  requireShape(new TextEncoder().encode(text).length <= 2 * 1024 * 1024);
  const data: unknown = JSON.parse(text);
  requireShape(record(data) && typeof data.theme_id === 'string');
  let i = 0;
  const skip = () => { while (i < text.length && /\s/.test(text[i])) i++; };
  const string = () => {
    i++;
    while (text[i] !== '"') i += text[i] === '\\' ? 2 : 1;
    i++;
  };
  function visit(depth: number): Span {
    requireShape(depth <= 64);
    skip();
    const start = i;
    if (text[i] === '{' || text[i] === '[') {
      const members = text[i++] === '{' ? new Map<string, Member>() : undefined;
      const close = members ? '}' : ']';
      skip();
      while (text[i] !== close) {
        if (members) {
          const keyStart = i;
          string();
          const key = JSON.parse(text.slice(keyStart, i)) as string;
          requireShape(!members.has(key));
          skip();
          i++;
          members.set(key, {keyStart, value: visit(depth + 1)});
        } else visit(depth + 1);
        skip();
        if (text[i] === ',') { i++; skip(); }
      }
      return {start, end: ++i, members};
    }
    if (text[i] === '"') string();
    else while (i < text.length && !/[\s,\]}]/.test(text[i])) i++;
    return {start, end: i};
  }
  const root = visit(1);
  const groups = data.design_tokens ?? {};
  requireShape(record(groups));
  let count = 0;
  for (const [name, values] of Object.entries(groups)) {
    requireShape(['colors','radii','spacing','shadows','fonts'].includes(name) && record(values));
    for (const value of Object.values(values)) {
      requireShape(typeof value === 'string');
      count++;
    }
  }
  return {root, theme: data.theme_id, tokens: groups as Tokens, count};
}

export function readStyleTokens(source: string) {
  const {theme, tokens, count} = parse(source);
  return {theme, tokens, count};
}

export const isRadius = (key: StyleKey) => key === 'button' || key === 'card';
const groupOf = (key: StyleKey) => isRadius(key) ? 'radii' : 'colors';
export function normalized(key: StyleKey, value?: string) {
  if (value === undefined) return;
  if (!isRadius(key)) return /^#[0-9a-f]{6}$/i.test(value) ? value.toUpperCase() : undefined;
  if (value === '0') return '0px';
  if (/^(0|[1-9]\d?)px$/.test(value) && parseInt(value) <= 48) return value;
}
export function binding(tokens: Tokens, key: StyleKey) {
  const alias = key === 'primary-text' ? 'primary_text' : key === 'text' ? 'ink' : undefined;
  return {original: tokens[groupOf(key)]?.[key], alias, fallback: alias ? tokens.colors?.[alias] : undefined};
}

export function changeKey(tokens: Tokens, changes: Changes, key: StyleKey, value: string | null | undefined) {
  const {original} = binding(tokens, key);
  const next = {...changes};
  if (value === undefined || (value === null && original === undefined)
      || (value !== null && normalized(key, value) !== undefined && normalized(key, value) === normalized(key, original))) {
    delete next[key];
  } else next[key] = value;
  return next;
}

function replace(text: string, parent: Span, key: string, value: string | null) {
  const entries = parent.members!;
  const member = entries.get(key);
  if (member && value !== null) {
    return text.slice(0, member.value.start) + value + text.slice(member.value.end);
  }
  if (member) {
    const all = Array.from(entries.values());
    const at = all.indexOf(member);
    const prev = all[at - 1], next = all[at + 1];
    const start = prev ? text.indexOf(',', prev.value.end) : member.keyStart;
    const end = !prev && next ? text.indexOf(',', member.value.end) + 1 : member.value.end;
    return text.slice(0, start) + text.slice(end);
  }
  if (value === null) return text;
  const at = parent.end - 1;
  return text.slice(0, at) + (entries.size ? ',' : '') + JSON.stringify(key) + ':' + value + text.slice(at);
}

export function patchStyleTokens(source: string, changes: Changes) {
  let text = source;
  let parsed = parse(source);
  for (const key of styleKeys) {
    const raw = changes[key];
    if (raw === undefined) continue;
    const value = raw === null ? null : normalized(key, raw);
    if (value === undefined) throw new Error('Invalid store style');
    if (!(key in changeKey(parsed.tokens, {}, key, value))) continue;
    const group = groupOf(key);
    const root = parsed.root;
    const tokens = root.members!.get('design_tokens')?.value;
    const members = tokens?.members?.get(group)?.value;
    if (members) text = replace(text, members, key, value === null ? null : JSON.stringify(value));
    else if (tokens?.members) text = replace(text, tokens, group, JSON.stringify({[key]:value}));
    else text = replace(text, root, 'design_tokens', JSON.stringify({[group]:{[key]:value}}));
    parsed = parse(text);
  }
  if (parsed.count > 1000) throw new RangeError('Token limit');
  return text;
}

export function lowContrast(a: string, b: string) {
  function luminance(hex: string) {
    const [r,g,b] = [1,3,5].map(i => {
      const c = parseInt(hex.slice(i,i+2),16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c+0.055)/1.055) ** 2.4;
    });
    return 0.2126*r + 0.7152*g + 0.0722*b;
  }
  const x = luminance(a), y = luminance(b);
  return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05) < 4.5;
}

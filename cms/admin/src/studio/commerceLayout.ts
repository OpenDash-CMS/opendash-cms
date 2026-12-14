// Keep this contract in lockstep with opendash-core/builder/commerce_layout.rs.
// The file API always validates the submitted tree again.
export const components = {
  cart: ['cart-items', 'cart-coupon', 'cart-summary'],
  checkout: ['checkout-contact', 'checkout-address', 'shipping-methods', 'payment-methods', 'checkout-summary', 'checkout-submit'],
  account: ['customer-account', 'customer-addresses'],
  'account-orders': ['customer-orders', 'customer-downloads'],
  'order-lookup': ['order-tracking'],
  'order-received': ['order-confirmation'],
  'download-claim': ['customer-downloads'],
} as const;
export type Route = keyof typeof components;
export const routes = Object.keys(components) as Route[];
export const groups = ['core/stack', 'core/row', 'core/column'];
export const form = 'core/checkout-form';
export interface LayoutNode {
  id: string;
  block_id: string;
  children?: LayoutNode[];
  props?: Record<string, never>;
  meta?: null;
}
export interface Layout { schema_version: 1; blocks: LayoutNode[] }
export type LayoutIssue = 'shape' | 'id' | 'bounds' | 'component' | 'missing' | 'root' | 'empty' | 'static' | 'json';
export class InvalidLayout extends Error {
  readonly issue: LayoutIssue;
  constructor(path: string, issue: LayoutIssue) {
    super(path);
    this.issue = issue;
  }
}

export function layoutPaths(route: Route, locale: string, files: { path: string }[]) {
  const base = 'templates/commerce/' + route + '.json';
  const local = 'templates/commerce/' + locale.toLowerCase() + '/' + route + '.json';
  const shared = files.some(f => f.path === base) ? base : undefined;
  const localized = /^[a-zA-Z0-9_-]{1,32}$/.test(locale) && files.some(f => f.path === local) ? local : undefined;
  return { shared, localized, effective: localized ?? shared };
}

function record(x: unknown): x is Record<string, unknown> {
  return !!x && typeof x === 'object' && !Array.isArray(x);
}

export function validateLayout(route: Route, value: unknown): asserts value is Layout {
  if (!record(value) || value.schema_version !== 1 || !Array.isArray(value.blocks)
    || Object.keys(value).some(k => !['blocks', 'schema_version'].includes(k))) throw new InvalidLayout('$', 'shape');
  const required = new Set(components[route].map(name => 'core/' + name));
  const ids = new Set<string>();
  if (route === 'checkout' && (value.blocks.length !== 1 || value.blocks[0]?.block_id !== form))
    throw new InvalidLayout('blocks', 'root');
  function visit(nodes: unknown[], path: string, depth: number) {
    nodes.forEach((n, index) => {
      const at = path + '[' + index + ']';
      if (depth > 8 || ids.size >= 512) throw new InvalidLayout(at, 'bounds');
      if (!record(n) || typeof n.block_id !== 'string' || Object.keys(n).some(k => !['block_id', 'id', 'children', 'props', 'meta'].includes(k))
        || ('children' in n && !Array.isArray(n.children))) throw new InvalidLayout(at, 'shape');
      if (typeof n.id !== 'string' || !/^[a-zA-Z0-9_-]{1,128}$/.test(n.id) || ids.has(n.id)) throw new InvalidLayout(at + '.id', 'id');
      ids.add(n.id);
      if (n.meta != null || ('props' in n && (!record(n.props) || Object.keys(n.props).length))) throw new InvalidLayout(at, 'static');
      const children = Array.isArray(n.children) ? n.children : [];
      if (groups.includes(n.block_id) || (route === 'checkout' && depth === 1 && n.block_id === form)) {
        if (!children.length) throw new InvalidLayout(at, 'empty');
        visit(children, at + '.children', depth + 1);
      } else if (children.length || !required.delete(n.block_id)) throw new InvalidLayout(at, 'component');
    });
  }
  visit(value.blocks, 'blocks', 1);
  if (required.size) throw new InvalidLayout('blocks (' + [...required].join(', ') + ')', 'missing');
}

export function parseLayout(route: Route, content: string) {
  let doc: unknown;
  try { doc = JSON.parse(content); } catch { throw new InvalidLayout('$', 'json'); }
  validateLayout(route, doc);
  return doc;
}

export type Operation = 'up' | 'down' | 'wrap' | 'ungroup' | 'type';
export function editLayout(route: Route, current: Layout, id: string, op: Operation, group = groups[0], count = 1) {
  const next = structuredClone(current);
  const ids = new Set<string>();
  function locate(nodes: LayoutNode[]): LayoutNode[] | undefined {
    let found: LayoutNode[] | undefined;
    for (const n of nodes) {
      ids.add(n.id);
      if (n.id === id) found = nodes;
      if (n.children) found = locate(n.children) ?? found;
    }
    return found;
  }
  const siblings = locate(next.blocks);
  if (!siblings || !groups.includes(group)) throw new InvalidLayout('blocks', 'shape');
  const i = siblings.findIndex(n => n.id === id);
  const node = siblings[i];
  if (node.block_id === form) throw new InvalidLayout(id, 'root');
  let selected = id;
  if (op === 'up' || op === 'down') {
    const j = i + (op === 'up' ? -1 : 1);
    if (!siblings[j]) throw new InvalidLayout(id, 'bounds');
    [siblings[i], siblings[j]] = [siblings[j], siblings[i]];
  } else if (op === 'wrap') {
    if (!Number.isInteger(count) || count < 1 || i + count > siblings.length) throw new InvalidLayout(id, 'bounds');
    let seq = 1;
    while (ids.has('group-' + seq)) seq++;
    selected = 'group-' + seq;
    siblings.splice(i, count, { id: selected, block_id: group, children: siblings.slice(i, i + count) });
  } else if (op === 'ungroup' && node.children?.length) {
    selected = node.children[0].id;
    siblings.splice(i, 1, ...node.children);
  } else if (op === 'type' && node.children?.length) {
    node.block_id = group;
  } else throw new InvalidLayout(id, 'component');
  validateLayout(route, next);
  return { doc: next, selected };
}

export function coreLayout(route:Route):Layout {
  const nodes=components[route].map(id=>({id,block_id:'core/'+id}));
  const blocks=route==='checkout'?[{id:'checkout-form',block_id:form,children:nodes}]:nodes;
  const doc={schema_version:1 as const,blocks};
  validateLayout(route,doc);
  return doc;
}

export function creationPath(route:Route,locale:string,local:boolean,files:{path:string}[],languages:string[]){
  const code=locale.toLowerCase();
  if(!/^[a-z0-9_-]{1,32}$/.test(code)||!languages.includes(code))return;
  const {localized,effective}=layoutPaths(route,locale,files);
  if(localized || (local ? languages.length<2 : !!effective))return;
  return 'templates/commerce/'+(local?code+'/':'')+route+'.json';
}

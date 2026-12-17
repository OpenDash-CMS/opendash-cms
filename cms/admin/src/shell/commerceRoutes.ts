import type { Role } from '../types.ts';
import type { ParsedRoute } from './router.ts';

const ADMIN_ONLY_COMMERCE_SUBS = new Set([
  'attributes',
  'customers',
  'discounts',
  'flash-sales',
  'reviews',
  'settings',
]);

export function parseCommerceRoute(
  segs: string[],
  params: URLSearchParams,
  tableSuffix: string,
  rawHash: string,
): ParsedRoute {
  const sub = segs[1];
  if (!sub || sub === 'overview') {
    return { view: 'commerce', sub: 'overview', rawHash: '#/commerce/overview' };
  }
  if (sub === 'products' || sub === 'inventory' || sub === 'customers') {
    return { view: 'commerce', sub, rawHash: `#/commerce/${sub}${tableSuffix}` };
  }
  if (sub === 'orders') {
    if (segs.length === 2) {
      return { view: 'commerce', sub: 'orders', rawHash: `#/commerce/orders${tableSuffix}` };
    }
    if (segs.length === 3 && /^[1-9]\d*$/.test(segs[2]) && Number.isSafeInteger(Number(segs[2]))) {
      return {
        view: 'commerce',
        sub: 'order-detail',
        entryId: Number(segs[2]),
        rawHash: `#/commerce/orders/${segs[2]}`,
      };
    }
    return { view: 'commerce', sub: 'invalid', rawHash };
  }
  if (sub === 'discounts' || sub === 'flash-sales' || sub === 'reviews' || sub === 'attributes') {
    return { view: 'commerce', sub, rawHash: `#/commerce/${sub}` };
  }
  if (sub === 'settings') {
    const rawTab = params.get('tab')?.trim();
    const tab = rawTab === 'general' || rawTab === 'products' || rawTab === 'payments' || rawTab === 'shipping' ? rawTab : undefined;
    return { view: 'commerce', sub: 'settings', ...(tab ? { tab } : {}), rawHash: tab ? `#/commerce/settings?tab=${tab}` : '#/commerce/settings' };
  }
  return { view: 'commerce', sub: 'invalid', rawHash };
}

export function isCommerceRouteAllowed(sub: string, role: Role): boolean {
  if (role === 'admin') return true;
  return !ADMIN_ONLY_COMMERCE_SUBS.has(sub);
}

export const commerceRoutes: Record<string, readonly string[]> = {
  cart: ['cart-items', 'cart-coupon', 'cart-summary'],
  checkout: ['checkout-contact', 'checkout-address', 'shipping-methods', 'payment-methods', 'checkout-summary', 'checkout-submit'],
  'order-received': ['order-confirmation'],
  'order-lookup': ['order-tracking'],
  account: ['customer-account', 'customer-addresses'],
  'account-orders': ['customer-orders', 'customer-downloads'],
  'download-claim': ['customer-downloads'],
};

export function commerceDocument(route: string) {
  if (!Object.hasOwn(commerceRoutes, route)) throw new Error('Invalid commerce route');
  const nodes = commerceRoutes[route].map(id => ({ id, block_id: 'core/' + id }));
  const blocks = route === 'checkout'
    ? [{ id: 'checkout', block_id: 'core/checkout-form', children: nodes }]
    : nodes;
  return JSON.stringify({ schema_version: 1, blocks }, null, 2);
}

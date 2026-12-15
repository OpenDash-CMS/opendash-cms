// Admin mirrors the field constraints. The server remains authoritative on submit.
export function validFieldEmail(value: string): boolean {
  if (value.length > 254 || /[^!-~]/.test(value)) return false;
  const [local, host, extra] = value.split('@');
  if (!local || !host || extra !== undefined || local.length > 64 ||
      local.startsWith('.') || local.endsWith('.') || local.includes('..') ||
      !/^[a-zA-Z0-9.!#$%&'*+/=?^_\x60{|}~-]+$/.test(local)) return false;
  const labels = host.split('.');
  return labels.length >= 2 && labels[labels.length - 1].length >= 2 &&
    labels.every(s => /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/i.test(s));
}

export function validFieldUrl(value: string): boolean {
  if (new TextEncoder().encode(value).length > 2048 || /[\s\x00-\x1f\x7f]/.test(value)) return false;
  if (value.startsWith('#')) return /^#[\w-]{0,128}$/.test(value);
  if (value.startsWith('/')) return !value.startsWith('//') && !value.includes('\\') && !value.includes('..');
  if (/^tel:/i.test(value)) return /^tel:[0-9+().*#-]{1,64}$/i.test(value) && /\d/.test(value);
  if (/^mailto:/i.test(value)) {
    const address = value.slice(7).split('?')[0];
    const at = address.indexOf('@');
    const host = address.slice(at + 1);
    return at > 0 && !value.includes('\\') && host.includes('.') && !host.startsWith('.') && !host.endsWith('.');
  }
  if (!/^https?:\/\//i.test(value)) return false;
  try {
    const url = new URL(value);
    return !!url.hostname && !url.username && !url.password;
  } catch {
    return false;
  }
}

export type NumericLimits = { min?: number; max?: number; step?: number };
export function parseTypedNumber(text: string, {min, max, step}: NumericLimits): number | null | undefined {
  if (text === '') return null;
  if (!/^[+-]?(?:\d+|\d*[.,]\d+)(?:e[+-]?\d+)?$/i.test(text)) return undefined;
  const n = Number(text.replace(',', '.'));
  if (!Number.isFinite(n) || (min != null && n < min) || (max != null && n > max)) return undefined;
  if (step != null && step > 0) {
    const ticks = (n - (min ?? 0)) / step;
    if (!Number.isFinite(ticks) || Math.abs(ticks - Math.round(ticks)) > Math.min(1e-7, 8 * Number.EPSILON * Math.max(1, Math.abs(ticks), Math.abs(n / step)))) return undefined;
  }
  return n;
}

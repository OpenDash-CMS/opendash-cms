export type AttachFieldGroupParam = 'content_type' | 'taxonomy_term' | 'options_page';

export interface FieldGroupLocationPrefill {
  param: AttachFieldGroupParam;
  value: string;
}

const ALLOWED_PREFILL_PARAMS: ReadonlySet<string> = new Set<AttachFieldGroupParam>([
  'content_type',
  'taxonomy_term',
  'options_page',
]);

const SAFE_PREFILL_VALUE_RE = /^[a-z][a-z0-9_:-]{0,127}$/;

export function buildAttachFieldGroupHash(param: AttachFieldGroupParam, value: string): string {
  const qs = new URLSearchParams({ param, value });
  return `#/content-structure/field-groups/new?${qs.toString()}`;
}

export function parseFieldGroupPrefillFromHash(hash: string): FieldGroupLocationPrefill | null {
  const qIdx = hash.indexOf('?');
  if (qIdx < 0) return null;
  const params = new URLSearchParams(hash.slice(qIdx + 1));
  const param = params.get('param') ?? '';
  const value = params.get('value') ?? '';
  if (!ALLOWED_PREFILL_PARAMS.has(param) || !SAFE_PREFILL_VALUE_RE.test(value)) {
    return null;
  }
  return { param: param as AttachFieldGroupParam, value };
}

import type { FieldSpec } from '../../fields/types.ts';

export const ENTRY_CARD_DISPLAY_KEYS: ReadonlySet<string> = new Set([
  'show_image',
  'aspect_ratio',
  'show_taxonomy',
  'show_date',
  'show_author',
  'show_reading_time',
  'show_excerpt',
  'excerpt_lines',
  'readmore_label',
]);

/** Structurally collapses `od_fs_acc_<n>`..`od_fs_end_<n>` accordion pairs whose body became empty. */
export function pruneEmptyFieldSetAccordions(fields: readonly FieldSpec[]): FieldSpec[] {
  const skipIndices = new Set<number>();
  for (let i = 0; i < fields.length; i += 1) {
    const start = fields[i];
    if (start.type !== 'accordion' || start.endpoint || !start.key.startsWith('od_fs_acc_')) {
      continue;
    }
    const suffix = start.key.slice('od_fs_acc_'.length);
    const endKey = `od_fs_end_${suffix}`;
    let endIdx = -1;
    for (let j = i + 1; j < fields.length; j += 1) {
      const candidate = fields[j];
      if (candidate.type === 'accordion' && candidate.endpoint && candidate.key === endKey) {
        endIdx = j;
        break;
      }
    }
    if (endIdx < 0) continue;
    let hasBody = false;
    for (let k = i + 1; k < endIdx; k += 1) {
      if (fields[k].type !== 'tab' && fields[k].type !== 'accordion') {
        hasBody = true;
        break;
      }
    }
    if (!hasBody) {
      skipIndices.add(i);
      skipIndices.add(endIdx);
    }
  }
  return fields.filter((_, idx) => !skipIndices.has(idx));
}

import { listUsers, type UserSummary } from '../../api/auth.ts';
import { __ } from '../../i18n/index.tsx';
import { formatDateTime } from '../../i18n/format.ts';

export function userCreatedAt(value?: string): string {
  if (!value || Number.isNaN(new Date(value).getTime())) return '—';
  return formatDateTime(value, { dateStyle: 'medium', timeStyle: 'short' });
}

/** Explicit conflict review cannot assume the account still matches the list filters. */
export async function loadUserForReview(id: number): Promise<UserSummary> {
  let offset = 0;
  while (true) {
    const page = await listUsers(100, offset);
    const found = page.items.find(person => person.id === id);
    if (found) return found;
    offset += page.items.length;
    if (!page.items.length || offset >= page.total) throw new Error(__("The account no longer exists. Your input is retained for copying."));
  }
}

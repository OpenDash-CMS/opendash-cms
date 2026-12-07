import { listUsers, type UserRole, type UserSummary } from '../../api/auth.ts';
import { __ } from '../../i18n/index.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';

export type TwoFaFilter = '' | 'enabled' | 'disabled';
export type UserSortBy = 'id_asc' | 'username_asc' | 'created_desc' | 'created_asc';

export function userCreatedAt(value?: string): string {
  if (!value || Number.isNaN(new Date(value).getTime())) return '—';
  return formatSiteDateTime(value);
}

/** Explicit conflict review cannot assume the account still matches the list filters. */
export async function loadUserForReview(id: number): Promise<UserSummary> {
  let offset = 0;
  while (true) {
    const page = await listUsers(100, offset);
    const found = page.items.find(person => person.id === id);
    if (found) return found;
    offset += page.items.length;
    if (!page.items.length || offset >= page.total) {
      throw new Error(__("The account no longer exists. Your input is retained for copying."));
    }
  }
}

export function filterAndSortUsers(
  items: readonly UserSummary[],
  opts: { twoFaFilter: TwoFaFilter; sortBy: UserSortBy },
): UserSummary[] {
  const filtered = items.filter((item) => {
    if (opts.twoFaFilter === 'enabled') return Boolean(item.totp_enabled);
    if (opts.twoFaFilter === 'disabled') return !item.totp_enabled;
    return true;
  });
  const sorted = [...filtered];
  sorted.sort((a, b) => {
    if (opts.sortBy === 'username_asc') {
      return a.username.localeCompare(b.username, undefined, { sensitivity: 'base' }) || a.id - b.id;
    }
    if (opts.sortBy === 'created_desc' || opts.sortBy === 'created_asc') {
      const ta = Date.parse(a.created_at);
      const tb = Date.parse(b.created_at);
      const cmp = Number.isFinite(ta) && Number.isFinite(tb)
        ? ta - tb
        : a.created_at.localeCompare(b.created_at);
      if (cmp !== 0) return opts.sortBy === 'created_desc' ? -cmp : cmp;
      return a.id - b.id;
    }
    return a.id - b.id;
  });
  return sorted;
}

export async function fetchAllMatchingUsers(filters: {
  q?: string;
  role?: UserRole | '';
  signal?: AbortSignal;
}): Promise<UserSummary[]> {
  const items: UserSummary[] = [];
  let offset = 0;
  while (true) {
    const page = await listUsers(100, offset, filters);
    items.push(...page.items);
    offset += page.items.length;
    if (!page.items.length || offset >= page.total) break;
  }
  return items;
}

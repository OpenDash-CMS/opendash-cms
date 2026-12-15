export const MAX_RECENT_BLOCKS = 6;

export interface RecentScopeParts {
  siteInstanceId?: string | null;
  userId?: string | number | null;
  userRole?: string | null;
  authGeneration?: number | null;
  activeThemeId?: string | null;
}

/** In-memory Studio session store only; never persists tokens, props, or content. */
const sessionRecentByScope = new Map<string, string[]>();

function cleanPart(value: string | number | null | undefined): string {
  if (value === null || value === undefined) return '';
  return String(value).trim();
}

export function buildRecentScopeKey(parts: RecentScopeParts): string | null {
  const site = cleanPart(parts.siteInstanceId);
  const user = cleanPart(parts.userId);
  const theme = cleanPart(parts.activeThemeId);
  if (!site || !user || !theme) return null;
  return JSON.stringify([
    site,
    user,
    cleanPart(parts.userRole),
    parts.authGeneration ?? 0,
    theme,
  ]);
}

export function recordRecentBlock(scopeKey: string | null | undefined, blockId: string): void {
  if (!scopeKey || !blockId) return;
  try {
    const existing = sessionRecentByScope.get(scopeKey) ?? [];
    const next = [blockId, ...existing.filter(id => id !== blockId)].slice(0, MAX_RECENT_BLOCKS);
    sessionRecentByScope.set(scopeKey, next);
  } catch {
    // Non-fatal: block insertion always succeeds even if history tracking fails.
  }
}

export function getRecentBlocks(scopeKey: string | null | undefined): string[] {
  if (!scopeKey) return [];
  try {
    return [...(sessionRecentByScope.get(scopeKey) ?? [])];
  } catch {
    return [];
  }
}

export function clearRecentBlocks(scopeKey?: string | null): void {
  try {
    if (scopeKey) sessionRecentByScope.delete(scopeKey);
    else sessionRecentByScope.clear();
  } catch {
    // Non-fatal cleanup guard.
  }
}

export function filterRecentIds<T extends { block_id: string }>(
  recentIds: readonly string[],
  findItem: (blockId: string) => T | undefined,
  canUse: (item: T) => boolean,
): T[] {
  const result: T[] = [];
  const seen = new Set<string>();
  for (const id of recentIds) {
    if (!id || seen.has(id)) continue;
    const item = findItem(id);
    if (!item || !canUse(item)) continue;
    seen.add(id);
    result.push(item);
  }
  return result;
}

import type { ConflictPolicy } from '../../api/redirects.ts';

export type RedirectModalMode = 'create' | 'edit' | 'from_404' | 'csv_import';

export interface RedirectsDraftRecord {
  modalMode: RedirectModalMode;
  editingId: number | null;
  baselineVersion: number | null;
  sourcePath: string;
  targetUrl: string;
  statusCode: 301 | 302;
  enabled: boolean;
  note: string;
  resolveNotFound: boolean;
  csvText: string;
  conflictPolicy: ConflictPolicy;
  staleConflict: boolean;
  dirty: boolean;
}

// Module-level RAM draft store (no localStorage/sessionStorage per OpenDash security rule).
const draftStore = new Map<string, RedirectsDraftRecord>();

export function redirectsDraftKey(siteInstanceId: string, userId: number, namespace = 'redirects'): string {
  return `${siteInstanceId}:${userId}:${namespace}`;
}

export function getRedirectsDraft(
  siteInstanceId: string,
  userId: number, namespace = 'redirects',
): RedirectsDraftRecord | undefined {
  return draftStore.get(redirectsDraftKey(siteInstanceId, userId, namespace));
}

export function setRedirectsDraft(
  siteInstanceId: string,
  userId: number,
  draft: RedirectsDraftRecord, namespace = 'redirects',
): void {
  draftStore.set(redirectsDraftKey(siteInstanceId, userId, namespace), draft);
}

export function discardRedirectsDraft(siteInstanceId: string, userId: number, namespace?: string): void {
  for (const key of draftStore.keys()) {
    if (namespace ? key === redirectsDraftKey(siteInstanceId, userId, namespace) : key.startsWith(`${siteInstanceId}:${userId}:`)) draftStore.delete(key);
  }
}

export function clearRedirectsDrafts(): void {
  draftStore.clear();
}

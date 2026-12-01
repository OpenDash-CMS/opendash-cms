import type { BuilderDocument } from '../builder/document.ts';

export interface TemplateDraftOwner { site: string; user: number | null; role: string | null; reset: number }

export function templateDraftIdentity(
  owner: TemplateDraftOwner, theme: string | null, target: string | null,
  region: string | null, locale: string,
): string | null {
  return theme?.trim() && target && owner.user !== null
    ? JSON.stringify([owner.site, owner.user, owner.role, owner.reset, theme, target, region, locale])
    : null;
}

export function templateDocumentDirty(document: BuilderDocument, saved: BuilderDocument, replacement: boolean): boolean {
  return replacement || JSON.stringify(document) !== JSON.stringify(saved);
}

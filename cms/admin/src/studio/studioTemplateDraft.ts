import { countBlocksByType, type BuilderDocument } from '../builder/document.ts';
import type { EntryContentRule } from '../api/studio.ts';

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

export function templateEntryContentValid(document: BuilderDocument, rule: EntryContentRule): boolean {
  const slots = countBlocksByType(document, 'core/entry-content');
  if (rule === 'required_or_entry_block') return slots === 1;
  return rule === 'optional_max_one' ? slots <= 1 : slots === 0;
}

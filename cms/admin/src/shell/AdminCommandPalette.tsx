import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { OwnedContentTypeWithSettings } from '../api/content.ts';
import type { PluginAdminPageItem } from '../api/plugins.ts';
import { ADMIN_CONTROL_CLASS, AdminButton, AdminEmptyState } from '../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../components/ModalDialog.tsx';
import { useI18n } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import { isActiveDeclaredOptionsPage, type OptionsPageMenuItem, type ParentMenuItem } from './AdminShellMenu.tsx';

export interface CommandPaletteItem {
  id: string;
  label: string;
  group: string;
  hash: string;
  keywords?: string;
}

export function buildCommandPaletteItems({
  visibleMenu,
  cptTypes,
  optionsPages = [],
  pluginPages = [],
  isAdmin,
  __,
  _x,
}: {
  visibleMenu: ParentMenuItem[];
  cptTypes: OwnedContentTypeWithSettings[];
  optionsPages?: OptionsPageMenuItem[];
  pluginPages?: PluginAdminPageItem[];
  isAdmin: boolean;
  __: (msgid: string, params?: Record<string, string | number>) => string;
  _x: (msgid: string, context: string) => string;
}): CommandPaletteItem[] {
  const byHash = new Map<string, CommandPaletteItem>();
  const addItem = (item: CommandPaletteItem, preferLabel = false) => {
    const existing = byHash.get(item.hash);
    if (!existing) { byHash.set(item.hash, item); return; }
    const displacedLabel = preferLabel ? existing.label : item.label;
    if (preferLabel) {
      existing.label = item.label;
      existing.group = item.group;
    }
    const extra = [displacedLabel, item.keywords].filter(Boolean).join(' ');
    if (extra) existing.keywords = [existing.keywords, extra].filter(Boolean).join(' ');
  };

  for (const item of visibleMenu) {
    if (item.adminOnly && !isAdmin) continue;
    const parentLabel = metadataLabel(item, 'label', item.label);
    for (const child of (item.children ?? []).filter(c => !c.adminOnly || isAdmin)) {
      addItem({
        id: `nav:${child.hash}`,
        label: metadataLabel(child, 'label', child.label),
        group: parentLabel,
        hash: child.hash,
        keywords: `${parentLabel} ${item.id}`,
      });
    }
    addItem({ id: `nav:${item.id}`, label: parentLabel, group: item.group ?? __("Navigation"), hash: item.hash, keywords: item.id });
  }

  for (const ct of cptTypes) {
    const key = ct.descriptor.key;
    if (key === 'post' || key === 'page' || key === 'section' || key === 'pattern') continue;
    const label = ct.descriptor.settings?.menu_name?.trim() || metadataLabel(ct.descriptor, 'label', ct.descriptor.label);
    addItem({ id: `cpt:${key}`, label, group: __("Content"), hash: `#/cpt/${key}`, keywords: `${key} list` });
    addItem({ id: `cpt:${key}:new`, label: __("+ New {{label}}", { label }), group: label, hash: `#/cpt/${key}/new`, keywords: `${key} new create` }, true);
  }

  for (const page of optionsPages) {
    if (!isAdmin && page.min_edit_role !== 'editor') continue;
    const inStudio = isAdmin && page.parent_menu === 'appearance' && isActiveDeclaredOptionsPage(page);
    const hash = inStudio ? `#/studio/options/custom/${encodeURIComponent(page.page_key)}` : `#/options/${encodeURIComponent(page.page_key)}`;
    addItem({ id: `options:${page.page_key}`, label: page.menu_label, group: __("Options pages"), hash, keywords: page.page_key });
  }

  for (const page of pluginPages) {
    if (!isAdmin && page.required_role !== 'editor') continue;
    addItem({
      id: `plugin-page:${page.plugin_id}:${page.local_key}`,
      label: page.menu_label,
      group: __("Plugins"),
      hash: `#/plugin-pages/${encodeURIComponent(page.plugin_id)}/${encodeURIComponent(page.local_key)}`,
      keywords: `${page.plugin_id} ${page.local_key}`,
    });
  }

  addItem({ id: 'action:new-post', label: __("New post"), group: __("Quick actions"), hash: '#/posts/new', keywords: 'post create' });
  addItem({ id: 'action:new-page', label: __("New page"), group: __("Quick actions"), hash: '#/pages/new', keywords: 'page create' });
  addItem({ id: 'action:upload-media', label: __("Upload media"), group: __("Media library"), hash: '#/media/upload', keywords: 'media upload' });
  if (isAdmin) {
    addItem({ id: 'action:contact-inbox', label: _x("Contact inbox", "shell.contact"), group: __("Contact"), hash: '#/contact/inbox', keywords: 'contact messages submissions' });
    addItem({ id: 'action:404-log', label: __("404 Monitor"), group: __("Site Tools"), hash: '#/redirects/404-log', keywords: '404 redirects monitor' });
    addItem({ id: 'action:studio', label: __("Open Studio"), group: __("Appearance"), hash: '#/studio', keywords: 'studio customize' });
  }
  addItem({ id: 'action:profile', label: __("My profile"), group: __("Account"), hash: '#/users/profile', keywords: 'profile password 2fa' });
  return Array.from(byHash.values());
}

export const AdminCommandPalette: React.FC<{
  enabled: boolean;
  visibleMenu: ParentMenuItem[];
  cptTypes: OwnedContentTypeWithSettings[];
  optionsPages?: OptionsPageMenuItem[];
  pluginPages?: PluginAdminPageItem[];
  isAdmin: boolean;
  onNavigateHash: (hash: string) => void;
}> = ({ enabled, visibleMenu, cptTypes, optionsPages = [], pluginPages = [], isAdmin, onNavigateHash }) => {
  const { __, _x } = useI18n();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const items = useMemo(
    () => buildCommandPaletteItems({ visibleMenu, cptTypes, optionsPages, pluginPages, isAdmin, __, _x }),
    [visibleMenu, cptTypes, optionsPages, pluginPages, isAdmin, __, _x],
  );
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? items.filter(item => `${item.label} ${item.group} ${item.keywords ?? ''} ${item.hash}`.toLowerCase().includes(q)) : items;
  }, [items, query]);

  useEffect(() => { setActiveIndex(0); }, [query, open]);
  useEffect(() => {
    if (!enabled) { setOpen(false); return; }
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== 'k') return;
      if (!open && document.querySelector('dialog[open]')) return;
      event.preventDefault();
      setOpen(prev => !prev);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [enabled, open]);
  useEffect(() => {
    if (!open) { setQuery(''); return; }
    window.requestAnimationFrame(() => inputRef.current?.focus());
  }, [open]);

  if (!enabled) return null;
  const selectItem = (item: CommandPaletteItem) => { setOpen(false); onNavigateHash(item.hash); };
  const handleInputKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (filtered.length === 0) return;
    if (event.key === 'ArrowDown') { event.preventDefault(); setActiveIndex(i => (i + 1) % filtered.length); }
    else if (event.key === 'ArrowUp') { event.preventDefault(); setActiveIndex(i => (i - 1 + filtered.length) % filtered.length); }
    else if (event.key === 'Home') { event.preventDefault(); setActiveIndex(0); }
    else if (event.key === 'End') { event.preventDefault(); setActiveIndex(filtered.length - 1); }
    else if (event.key === 'Enter' && filtered[activeIndex]) { event.preventDefault(); selectItem(filtered[activeIndex]); }
  };
  const activeItem = filtered[activeIndex];

  return (
    <>
      <AdminButton
        type="button" variant="secondary" size="sm" data-testid="topbar-command-palette-btn"
        className="h-9" aria-haspopup="dialog" aria-expanded={open} aria-label={__("Quick jump")}
        onClick={() => setOpen(true)}
      >
        <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" />
        </svg>
        <span className="hidden sm:inline">{__("Quick jump")}</span>
        <kbd className="hidden rounded border border-zinc-200 bg-zinc-50 px-1.5 py-0.5 text-[10px] font-medium text-zinc-500 sm:inline">⌘K</kbd>
      </AdminButton>

      {open && (
        <ModalDialog testId="command-palette-modal" onClose={() => setOpen(false)} maxWidthClass="w-[min(36rem,calc(100vw-2rem))]" ariaLabelledBy="command-palette-title">
          <ModalDialogHeader title={__("Quick jump")} titleId="command-palette-title" onClose={() => setOpen(false)} />
          <div className="space-y-3">
            <input
              ref={inputRef} type="search" data-testid="command-palette-input" className={ADMIN_CONTROL_CLASS}
              value={query} onChange={event => setQuery(event.target.value)} onKeyDown={handleInputKeyDown}
              placeholder={__("Jump to page, content type, or setting…")}
              role="combobox" aria-autocomplete="list" aria-expanded={true} aria-controls="command-palette-listbox"
              aria-activedescendant={activeItem ? `cmd-opt-${activeIndex}` : undefined} aria-label={__("Search admin pages")}
            />
            {filtered.length === 0 ? (
              <AdminEmptyState className="py-6">{__("No matching admin pages found.")}</AdminEmptyState>
            ) : (
              <div id="command-palette-listbox" role="listbox" aria-label={__("Quick jump results")} className="max-h-72 space-y-0.5 overflow-y-auto pr-0.5">
                {filtered.map((item, idx) => {
                  const selected = idx === activeIndex;
                  const { id: itemId, label: itemLabel, group: itemGroup } = item;
                  return (
                    <button
                      key={itemId} id={`cmd-opt-${idx}`} type="button" role="option" aria-selected={selected}
                      data-testid="command-palette-option" onMouseEnter={() => setActiveIndex(idx)} onClick={() => selectItem(item)}
                      className={`flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-sm transition-colors ${
                        selected ? 'bg-od-accent-soft text-od-accent font-medium' : 'text-zinc-800 hover:bg-zinc-100'
                      }`}
                    >
                      <span className="min-w-0 truncate">{itemLabel}</span>
                      <span className="shrink-0 text-xs text-zinc-500">{itemGroup}</span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </ModalDialog>
      )}
    </>
  );
};

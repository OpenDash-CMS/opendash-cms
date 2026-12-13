import { commerceRoutes } from './commerceLayouts.ts';
import React, { useMemo, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import type { ThemeEditorFileEntry } from '../../api/themeEditor.ts';
import { AdminBadge, AdminButton, AdminLinkButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';

export type NewFilePreset = 'page' | 'single' | 'part' | 'partial' | 'asset_css' | 'block' | 'commerce';

interface ThemeFileTreeProps {
  files: ThemeEditorFileEntry[];
  selectedPath: string | null;
  dirtyPath: string | null;
  writable: boolean;
  busy: boolean;
  onSelectFile: (path: string) => void;
  onCreatePreset: (preset: NewFilePreset, slug: string) => Promise<void>;
}

const KIND_ORDER = [
  'manifest',
  'functions',
  'template',
  'template_part',
  'page_layout',
  'loader_template',
  'pattern',
  'block',
  'asset',
  'icon',
  'l10n',
  'docs',
  'other',
];

export const ThemeFileTree: React.FC<ThemeFileTreeProps> = ({
  files,
  selectedPath,
  dirtyPath,
  writable,
  busy,
  onSelectFile,
  onCreatePreset,
}) => {
  const { __ } = useI18n();
  const [filter, setFilter] = useState('');
  const [newOpen, setNewOpen] = useState(false);
  const [preset, setPreset] = useState<NewFilePreset>('page');
  const [slug, setSlug] = useState('');
  const [creating, setCreating] = useState(false);
  const [createErr, setCreateErr] = useState('');

  const kindLabel = (kind: string): string => {
    switch (kind) {
      case 'manifest':
        return __('Manifest');
      case 'functions':
        return __('Functions');
      case 'template':
        return __('Templates');
      case 'template_part':
        return __('Template parts');
      case 'page_layout':
        return __('Page layouts');
      case 'loader_template':
        return __('Partials & layouts');
      case 'pattern':
        return __('Patterns');
      case 'block':
        return __('Blocks');
      case 'asset':
        return __('Assets');
      case 'icon':
        return __('Icons');
      case 'l10n':
        return __('Languages');
      case 'docs':
        return __('Documentation');
      default:
        return __('Other');
    }
  };

  const grouped = useMemo(() => {
    const q = filter.trim().toLowerCase();
    const filtered = q ? files.filter(f => f.path.toLowerCase().includes(q)) : files;
    const byKind = new Map<string, ThemeEditorFileEntry[]>();
    for (const f of filtered) {
      const list = byKind.get(f.kind) ?? [];
      list.push(f);
      byKind.set(f.kind, list);
    }
    return KIND_ORDER.filter(k => byKind.has(k)).map(k => [k, byKind.get(k)!] as const);
  }, [files, filter]);

  const cleanSlug = slug.trim().toLowerCase().replace(/[^a-z0-9_-]/g, '-');
  const previewTargets = (() => {
    const s = cleanSlug || (preset === 'block' ? 'feature-card' : 'landing');
    switch (preset) {
      case 'commerce': return `templates/commerce/${s}.json`;
      case 'page':
        return `page-${s}.html`;
      case 'single':
        return `single-${s}.html`;
      case 'part':
        return `template-part/${s}.html`;
      case 'partial':
        return `partials/${s}.html`;
      case 'asset_css':
        return `assets/${s}.css`;
      case 'block':
        return `blocks/${s}/block.json + blocks/${s}/render.html`;
    }
  })();

  const handleConfirmCreate = async () => {
    const valid = /^[a-z0-9][a-z0-9-]{0,31}$/.test(cleanSlug);
    if (!valid) {
      setCreateErr(__('Enter a lowercase kebab-case slug (a-z, 0-9, -).'));
      return;
    }
    setCreateErr('');
    setCreating(true);
    try {
      await onCreatePreset(preset, cleanSlug);
      setNewOpen(false);
      setSlug('');
    } catch (err) {
      setCreateErr(err instanceof Error ? err.message : __('Could not create file.'));
    } finally {
      setCreating(false);
    }
  };

  return (
    <aside className="flex w-full flex-col gap-2.5 rounded-xl border border-zinc-200 bg-zinc-50/70 p-3 lg:h-[34rem] lg:w-72 lg:shrink-0">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-semibold uppercase tracking-wide text-zinc-600">
          {__('Files ({{count}})', { count: files.length })}
        </span>
        <AdminButton
          variant="secondary"
          size="sm"
          disabled={!writable || busy}
          onClick={() => {
            setCreateErr('');
            setNewOpen(true);
          }}
          data-testid="theme-editor-new-file-btn"
        >
          {__('New file')}
        </AdminButton>
      </div>
      <input
        type="search"
        value={filter}
        onChange={e => setFilter(e.target.value)}
        placeholder={__('Filter files…')}
        aria-label={__('Filter files')}
        data-testid="theme-editor-file-filter"
        className="h-8 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 placeholder:text-zinc-400 focus-visible:outline-2 focus-visible:outline-od-accent"
      />
      <div className="max-h-60 space-y-3 overflow-y-auto pr-0.5 lg:max-h-none lg:min-h-0 lg:flex-1" data-testid="theme-editor-file-tree">
        {grouped.length === 0 ? (
          <p className="py-4 text-center text-xs text-zinc-500">{__('No matching files.')}</p>
        ) : (
          grouped.map(([kind, entries]) => (
            <div key={kind}>
              <div className="mb-1 px-1 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
                {kindLabel(kind)}
              </div>
              <ul className="list-none space-y-0.5 pl-0">
                {entries.map(entry => {
                  const isSelected = entry.path === selectedPath;
                  const isDirty = entry.path === dirtyPath;
                  return (
                    <li key={entry.path}>
                      <AdminLinkButton
                        tone="unstyled"
                        onClick={() => onSelectFile(entry.path)}
                        data-testid={`theme-file-${entry.path}`}
                        className={`flex w-full items-center justify-between gap-1.5 rounded-md px-2 py-1 text-left text-xs ${
                          isSelected
                            ? 'bg-od-accent/10 font-medium text-od-accent'
                            : 'text-zinc-700 hover:bg-zinc-200/70'
                        }`}
                      >
                        <span className="truncate font-mono" title={entry.path}>
                          {entry.path}
                          {isDirty ? ' *' : ''}
                        </span>
                        {(entry.binary || !entry.editable) && (
                          <AdminBadge tone="neutral">{__('Read-only')}</AdminBadge>
                        )}
                      </AdminLinkButton>
                    </li>
                  );
                })}
              </ul>
            </div>
          ))
        )}
      </div>

      <ConfirmDialog
        open={newOpen}
        title={__('Create theme file')}
        description={__('Choose a preset template or block skeleton to scaffold cleanly.')}
        confirmLabel={__('Create')}
        tone="primary"
        busy={creating}
        testId="theme-editor-new-file-dialog"
        onCancel={() => !creating && setNewOpen(false)}
        onConfirm={() => void handleConfirmCreate()}
      >
        <div className="mt-3 space-y-3">
          <label className="block text-xs font-medium text-zinc-700">
            {__('Preset')}
            <select
              value={preset}
              onChange={e => { setPreset(e.target.value as NewFilePreset); setSlug(e.target.value === 'commerce' ? 'cart' : ''); }}
              data-testid="theme-editor-preset"
              className="mt-1 h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
            >
              <option value="commerce">{__('Commerce')}</option>
              <option value="page">{__('Page template (page-<slug>.html)')}</option>
              <option value="single">{__('Single CPT template (single-<type>.html)')}</option>
              <option value="part">{__('Template part (template-part/<key>.html)')}</option>
              <option value="partial">{__('MiniJinja partial (partials/<name>.html)')}</option>
              <option value="asset_css">{__('Stylesheet (assets/<name>.css)')}</option>
              <option value="block">{__('New block (blocks/<slug>/block.json + render.html)')}</option>
            </select>
          </label>
          <label className="block text-xs font-medium text-zinc-700">
            {__('Slug')}
            {preset === 'commerce' ? <select className="mt-1 block w-full rounded-md border border-zinc-300 p-2" value={slug} onChange={e => setSlug(e.target.value)}>
              {Object.keys(commerceRoutes).map(route => <option key={route} value={route}>{route}</option>)}
            </select> : <input
              type="text"
              value={slug}
              onChange={e => setSlug(e.target.value)}
              placeholder={preset === 'block' ? 'feature-card' : 'landing'}
              data-testid="theme-editor-new-slug"
              className="mt-1 h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 font-mono text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
            />}
          </label>
          <p className="rounded bg-zinc-100 px-2.5 py-1.5 font-mono text-xs text-zinc-700">
            {previewTargets}
          </p>
          {createErr && <p className="text-xs text-rose-700">{createErr}</p>}
        </div>
      </ConfirmDialog>
    </aside>
  );
};

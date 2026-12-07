import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useCallback, useEffect, useMemo, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  createOptionsPage,
  deleteOptionsPage,
  listOptionsPages,
  updateOptionsPage,
  type CustomOptionsPageDefinition,
  type CustomOptionsPageInput,
  type OptionsPageParentMenu,
} from '../../api/optionsPages.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_TOOLBAR_INPUT_CLASS,
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminEmptyState,
  AdminPageHeader,
} from '../../components/AdminPrimitives.tsx';
import { CoreIconSvg } from '../../components/CoreIcon.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { __ } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import { buildAttachFieldGroupHash } from '../field-groups/fieldGroupPrefill.ts';
import {
  emptyOptionsPageForm,
  OptionsPageFormCard,
  optionsPageFormFromDef,
  type PageFormState,
} from './OptionsPageFormCard.tsx';
export interface OptionsPagesListPageProps {
  user: AuthUser | null;
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onNavigateHash: (hash: string) => void;
  onChanged?: () => void;
}

export const OptionsPagesListPage: React.FC<OptionsPagesListPageProps> = ({
  user,
  csrfToken,
  onApiError,
  onDirtyChange,
  onNavigateHash,
  onChanged,
}) => {
  const [pages, setPages] = useState<CustomOptionsPageDefinition[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [activeKey, setActiveKey] = useState<string>('');
  const [menuPosText, setMenuPosText] = useState('50');
  const [form, setForm] = useState<PageFormState>(emptyOptionsPageForm);
  const [baseline, setBaseline] = useState<PageFormState>(emptyOptionsPageForm);
  const [manualKey, setManualKey] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [createdPageKey, setCreatedPageKey] = useState('');
  const [searchQuery, setSearchQuery] = useState('');
  const [parentFilter, setParentFilter] = useState<'all' | OptionsPageParentMenu>('all');
  const [deleteTarget, setDeleteTarget] = useState<CustomOptionsPageDefinition | null>(null);
  const [purgeValues, setPurgeValues] = useState(false);
  const confirmActionMessage = useAdminConfirm();

  const isNew = activeKey === '__new__';
  const activeDef = pages.find(p => p.page_key === activeKey) ?? null;
  const canEditForm =
    user?.role === 'admin' && (isNew || activeDef?.owner.kind === 'user');
  const dirty =
    (isNew && JSON.stringify(form) !== JSON.stringify(emptyOptionsPageForm())) ||
    (!isNew && activeDef !== null && JSON.stringify(form) !== JSON.stringify(baseline));

  const filteredPages = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return pages.filter(item => {
      if (parentFilter !== 'all' && item.parent_menu !== parentFilter) return false;
      if (!q) return true;
      return metadataLabel(item, 'title', item.title).toLowerCase().includes(q)
        || item.page_key.toLowerCase().includes(q)
        || item.menu_label.toLowerCase().includes(q);
    });
  }, [pages, parentFilter, searchQuery]);

  useEffect(() => {
    onDirtyChange?.(dirty);
  }, [dirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  const reload = useCallback(async (signal?: AbortSignal) => {
    setLoading(true);
    try {
      const list = await listOptionsPages(signal);
      if (signal?.aborted) return;
      setPages(list);
      setError('');
    } catch (cause) {
      if (signal?.aborted) return;
      setError(cause instanceof Error ? cause.message : __("Could not load custom options pages."));
      onApiError(cause, __("Could not load custom options pages."));
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, [onApiError]);

  useEffect(() => {
    const controller = new AbortController();
    void reload(controller.signal);
    return () => controller.abort();
  }, [reload]);

  const selectItem = async (key: string) => {
    if (key === activeKey) return;
    if (dirty && !(await confirmActionMessage(__("Discard unsaved changes to this options page?")))) return;
    setError('');
    setNotice('');
    setCreatedPageKey('');
    setActiveKey(key);
    if (key === '__new__') {
      const fresh = emptyOptionsPageForm();
      setForm(fresh);
      setBaseline(fresh);
      setMenuPosText(String(fresh.menu_position));
      setManualKey(false);
    } else {
      const found = pages.find(p => p.page_key === key);
      const next = found ? optionsPageFormFromDef(found) : emptyOptionsPageForm();
      setForm(next);
      setBaseline(next);
      setMenuPosText(String(next.menu_position));
      setManualKey(true);
    }
  };

  const handleSave = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!csrfToken || !canEditForm || busy) return;
    const key = form.page_key.trim();
    const title = form.title.trim();
    const menuLabel = form.menu_label.trim() || title;
    if (!/^[a-z][a-z0-9_]{0,63}$/.test(key)) {
      setError(__("Options page key must be snake_case (1 to 64 characters)."));
      return;
    }
    if (!title) {
      setError(__("Options page title is required."));
      return;
    }
    const payload: CustomOptionsPageInput = {
      page_key: key,
      title,
      menu_label: menuLabel,
      description: form.description.trim(),
      parent_menu: form.parent_menu,
      menu_icon: form.menu_icon.trim() || null,
      menu_position: Math.max(0, Math.min(1000, Math.round(form.menu_position || 50))),
      min_edit_role: form.min_edit_role,
    };

    setBusy(true);
    setError('');
    setNotice('');
    setCreatedPageKey('');
    try {
      const saved = isNew
        ? await createOptionsPage(payload, csrfToken)
        : await updateOptionsPage(activeDef!.page_key, activeDef!.version, payload, csrfToken);
      const nextForm = optionsPageFormFromDef(saved);
      setPages(prev => [...prev.filter(p => p.page_key !== saved.page_key), saved]);
      setActiveKey(saved.page_key);
      setForm(nextForm);
      setBaseline(nextForm);
      setMenuPosText(String(nextForm.menu_position));
      setManualKey(true);
      setNotice(__("Saved options page {{value1}} (v{{value2}}).", { value1: saved.page_key, value2: saved.version }));
      if (isNew) setCreatedPageKey(saved.page_key);
      onChanged?.();
    } catch (cause) {
      const msg = cause instanceof ApiClientError && cause.status === 412
        ? __("Options page changed concurrently (412). Reload and try again.")
        : cause instanceof Error
          ? cause.message
          : __("Could not save options page.");
      setError(msg);
      onApiError(cause, __("Could not save options page."));
    } finally {
      setBusy(false);
    }
  };

  const confirmDelete = async () => {
    if (!deleteTarget || !csrfToken || busy) return;
    setBusy(true);
    setError('');
    try {
      await deleteOptionsPage(deleteTarget.page_key, deleteTarget.version, csrfToken, purgeValues);
      setPages(prev => prev.filter(p => p.page_key !== deleteTarget.page_key));
      if (activeKey === deleteTarget.page_key) {
        const fresh = emptyOptionsPageForm();
        setActiveKey('');
        setForm(fresh);
        setBaseline(fresh);
        setMenuPosText(String(fresh.menu_position));
      }
      setNotice(__("Deleted options page {{value1}}.", { value1: deleteTarget.page_key }));
      setDeleteTarget(null);
      setPurgeValues(false);
      onChanged?.();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : __("Could not delete options page."));
      onApiError(cause, __("Could not delete options page."));
      setDeleteTarget(null);
    } finally {
      setBusy(false);
    }
  };

  const handleDiscard = async () => {
    if (dirty && !(await confirmActionMessage(__("Discard unsaved changes?")))) return;
    if (isNew) {
      const fresh = emptyOptionsPageForm();
      setActiveKey('');
      setForm(fresh);
      setBaseline(fresh);
      setMenuPosText(String(fresh.menu_position));
    } else {
      setForm({ ...baseline });
      setMenuPosText(String(baseline.menu_position));
    }
    setError('');
  };

  if (!user) return null;

  return (
    <section className="w-full min-w-0 space-y-5" data-testid="options-pages-list-page">
      <AdminPageHeader
        eyebrow={__("Content Models / Options pages")}
        title={__("Options pages")}
        description={__("Create custom settings screens attached to Admin navigation and bind field groups via location rules.")}
        actions={
          <>
            <AdminButton variant="secondary" size="sm" loading={loading} disabled={busy} onClick={() => void reload()}>
              {__("Reload")}
            </AdminButton>
            {user.role === 'admin' && (
              <AdminButton
                variant="primary"
                size="sm"
                disabled={busy || pages.length >= 64}
                data-testid="add-options-page-btn"
                onClick={() => void selectItem('__new__')}
              >
                {__("+ Add options page")}
              </AdminButton>
            )}
          </>
        }
      />

      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && (
        <AdminAlert tone="success">
          <span>{notice}</span>
          {createdPageKey && (
            <a
              href={buildAttachFieldGroupHash('options_page', `custom:${createdPageKey}`)}
              className="ml-2 font-medium text-od-accent hover:underline"
            >
              {__("Attach field group")}
            </a>
          )}
        </AdminAlert>
      )}

      <div className="flex flex-wrap items-center gap-2">
        <input
          type="search"
          className={ADMIN_TOOLBAR_INPUT_CLASS}
          aria-label={__("Search options pages")}
          placeholder={__("Search options pages…")}
          value={searchQuery}
          onChange={e => setSearchQuery(e.target.value)}
        />
        <select
          aria-label={__("Filter by parent menu")}
          className={ADMIN_TOOLBAR_SELECT_CLASS}
          value={parentFilter}
          onChange={e => setParentFilter(e.target.value as 'all' | OptionsPageParentMenu)}
        >
          <option value="all">{__("All menus")}</option>
          {(['settings', 'content', 'appearance', 'system', 'top_level'] as const).map(menu => (
            <option key={menu} value={menu}>{enumLabel(menu)}</option>
          ))}
        </select>
      </div>

      <div className={isNew || activeDef ? 'grid min-w-0 gap-5 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.35fr)]' : 'min-w-0 space-y-2.5'}>
        <div className="space-y-2.5">
          {!loading && filteredPages.length === 0 && (
            <AdminEmptyState>
              {pages.length === 0
                ? __("No custom options pages defined yet.")
                : __("No options pages match the current filter.")}
            </AdminEmptyState>
          )}
          {filteredPages.map(item => {
            const active = activeKey === item.page_key;
            return (
              <article
                key={item.page_key}
                data-options-page-key={item.page_key}
                className={`rounded-xl border p-3.5 transition-colors ${
                  active ? 'border-od-accent bg-blue-50/50' : 'border-zinc-200 bg-white'
                }`}
              >
                <div className="flex flex-col gap-3">
                  <div className="min-w-0 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      {item.menu_icon && <CoreIconSvg name={item.menu_icon} size={16} className="text-zinc-600" />}
                      <h3 className="text-sm font-semibold text-zinc-950">{metadataLabel(item, 'title', item.title)}</h3>
                      <span className="font-mono text-xs text-zinc-500">custom:{item.page_key}</span>
                    </div>
                    <p className="text-xs text-zinc-500">
                      {__("Menu")}: {item.menu_label} · {__("Parent")}: {enumLabel(item.parent_menu)} · {__("Role")}: {enumLabel(item.min_edit_role)} · v{item.version}
                    </p>
                    <div className="flex flex-wrap gap-1.5">
                      <AdminBadge tone="neutral">{enumLabel(item.owner.kind)}</AdminBadge>
                      {(item.provider_status !== 'active' || item.declaration_state !== 'declared') && (
                        <AdminBadge tone="warning">{enumLabel(item.provider_status)}</AdminBadge>
                      )}
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center justify-end gap-1.5 border-t border-zinc-100 pt-2.5">
                    <AdminButton
                      variant="secondary"
                      size="sm"
                      disabled={busy}
                      onClick={() => onNavigateHash(
                        user.role === 'admin' && item.parent_menu === 'appearance' && item.provider_status === 'active' && item.declaration_state === 'declared'
                          ? `#/studio/options/custom/${encodeURIComponent(item.page_key)}`
                          : `#/options/${encodeURIComponent(item.page_key)}`,
                      )}
                    >
                      {user.role === 'admin' && item.parent_menu === 'appearance' && item.provider_status === 'active' && item.declaration_state === 'declared'
                        ? __("Open in Studio")
                        : __("Open screen")}
                    </AdminButton>
                    <AdminButton
                      variant="secondary"
                      size="sm"
                      disabled={busy}
                      onClick={() => void selectItem(item.page_key)}
                    >
                      {__("Configure")}
                    </AdminButton>
                    {item.owner.kind === 'user' && user.role === 'admin' && (
                      <AdminButton
                        variant="danger"
                        size="sm"
                        disabled={busy}
                        onClick={() => {
                          setPurgeValues(false);
                          setDeleteTarget(item);
                        }}
                      >
                        {__("Delete")}
                      </AdminButton>
                    )}
                  </div>
                </div>
              </article>
            );
          })}
        </div>

        {(isNew || activeDef) && (
          <div className="min-w-0">
            <OptionsPageFormCard
              isNew={isNew}
              activeDef={activeDef}
              canEditForm={canEditForm}
              busy={busy}
              dirty={dirty}
              csrfToken={csrfToken}
              form={form}
              manualKey={manualKey}
              menuPosText={menuPosText}
              onChangeForm={setForm}
              onManualKeyChange={setManualKey}
              onMenuPosTextChange={setMenuPosText}
              onSubmit={e => void handleSave(e)}
              onDiscard={() => void handleDiscard()}
              onClose={() => void selectItem('')}
            />
          </div>
        )}
      </div>

      {deleteTarget && (
        <ModalDialog
          testId="delete-options-page-dialog"
          ariaLabelledBy="delete-options-page-title"
          maxWidthClass="w-[min(28rem,calc(100vw-2rem))]"
          busy={busy}
          onClose={() => setDeleteTarget(null)}
        >
          <div className="space-y-4">
            <ModalDialogHeader
              title={__("Delete options page {{value1}}?", { value1: deleteTarget.title })}
              titleId="delete-options-page-title"
              busy={busy}
              onClose={() => setDeleteTarget(null)}
            />
            <p className="text-sm text-zinc-600">
              {__("Key")}: <code className="font-mono text-xs">{deleteTarget.page_key}</code>
            </p>
            <label className="flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-xs text-amber-950">
              <input
                type="checkbox"
                checked={purgeValues}
                disabled={busy}
                className={`mt-0.5 ${ADMIN_CHECKBOX_CLASS}`}
                onChange={e => setPurgeValues(e.target.checked)}
              />
              <span>{__("Also permanently purge all saved option values for this page")}</span>
            </label>
            <div className="flex justify-end gap-2">
              <AdminButton
                type="button"
                variant="secondary"
                autoFocus
                disabled={busy}
                onClick={() => setDeleteTarget(null)}
              >
                {__("Cancel")}
              </AdminButton>
              <AdminButton
                type="button"
                variant="danger"
                loading={busy}
                disabled={!csrfToken}
                onClick={() => void confirmDelete()}
              >
                {busy ? __("Deleting…") : __("Confirm delete")}
              </AdminButton>
            </div>
          </div>
        </ModalDialog>
      )}
    </section>
  );
};

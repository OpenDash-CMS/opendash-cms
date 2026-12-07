import React, { useRef, type FormEvent } from 'react';
import type {
  CustomOptionsPageDefinition,
  OptionsPageParentMenu,
} from '../../api/optionsPages.ts';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
} from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { IconPickerControl } from '../../fields/controls/VisualControls.tsx';
import { __ } from '../../i18n/index.tsx';
import type { FieldRole } from '../content/types.ts';
export interface PageFormState {
  page_key: string;
  title: string;
  menu_label: string;
  description: string;
  parent_menu: OptionsPageParentMenu;
  menu_icon: string;
  menu_position: number;
  min_edit_role: FieldRole;
}
const INPUT_CLASS = `mt-1 ${ADMIN_CONTROL_CLASS}`;
export function emptyOptionsPageForm(): PageFormState {
  return {
    page_key: '',
    title: '',
    menu_label: '',
    description: '',
    parent_menu: 'settings',
    menu_icon: 'settings',
    menu_position: 50,
    min_edit_role: 'admin',
  };
}
export function optionsPageFormFromDef(def: CustomOptionsPageDefinition): PageFormState {
  return {
    page_key: def.page_key,
    title: def.title,
    menu_label: def.menu_label,
    description: def.description,
    parent_menu: def.parent_menu,
    menu_icon: def.menu_icon ?? '',
    menu_position: def.menu_position,
    min_edit_role: def.min_edit_role,
  };
}
export function optionsPageKeyFromTitle(title: string): string {
  const cleaned = title
    .replace(/[\u0111\u0110]/g, 'd')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_+|_+$/g, '')
    .slice(0, 64);
  if (!cleaned) return 'options_page';
  return /^[a-z]/.test(cleaned) ? cleaned : `page_${cleaned}`.slice(0, 64);
}
interface OptionsPageFormCardProps {
  isNew: boolean;
  activeDef: CustomOptionsPageDefinition | null;
  canEditForm: boolean;
  busy: boolean;
  dirty: boolean;
  csrfToken: string | null;
  form: PageFormState;
  manualKey: boolean;
  menuPosText: string;
  onChangeForm: React.Dispatch<React.SetStateAction<PageFormState>>;
  onManualKeyChange: (manual: boolean) => void;
  onMenuPosTextChange: (text: string) => void;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onDiscard?: () => void;
  onClose: () => void;
}
export const OptionsPageFormCard: React.FC<OptionsPageFormCardProps> = ({
  isNew,
  activeDef,
  canEditForm,
  busy,
  dirty,
  csrfToken,
  form,
  manualKey,
  menuPosText,
  onChangeForm,
  onManualKeyChange,
  onMenuPosTextChange,
  onSubmit,
  onDiscard,
  onClose,
}) => {
  const formRef = useRef<HTMLFormElement>(null);
  useAdminSaveShortcut(
    canEditForm && !busy && Boolean(csrfToken) && (isNew || dirty),
    () => formRef.current?.requestSubmit(),
  );
  return (
  <form
    ref={formRef}
    onSubmit={onSubmit} className="space-y-4 rounded-xl border border-zinc-200 bg-zinc-50/40 p-4 sm:p-5"
    data-testid="options-page-form"
  >
    <h3 className="text-base font-semibold text-zinc-950">
      {isNew ? __("Create options page") : __("Configure {{value1}}", { value1: activeDef?.page_key ?? '' })}
    </h3>
    <div className="grid gap-3 sm:grid-cols-2">
      <label htmlFor="opt-page-title" className="block text-xs font-medium text-zinc-700">
        <span>{__("Page title *")}</span>
        <input
          id="opt-page-title" type="text"
          required
          maxLength={100} disabled={!canEditForm || busy} className={INPUT_CLASS} value={form.title}
          onChange={e => {
            const title = e.target.value;
            onChangeForm(prev => ({
              ...prev,
              title,
              menu_label: prev.menu_label === prev.title || !prev.menu_label ? title : prev.menu_label,
              page_key: isNew && !manualKey ? optionsPageKeyFromTitle(title) : prev.page_key,
            }));
          }}
        />
      </label>
      <label htmlFor="opt-page-key" className="block text-xs font-medium text-zinc-700">
        <span>{__("Page key *")}</span>
        <input
          id="opt-page-key" type="text"
          required
          maxLength={64} pattern="[a-z][a-z0-9_]*"
          autoCapitalize="none" autoCorrect="off"
          spellCheck={false} disabled={!isNew || !canEditForm || busy} className={`${INPUT_CLASS} font-mono text-xs`} value={form.page_key}
          onChange={e => {
            onManualKeyChange(true);
            onChangeForm(prev => ({ ...prev, page_key: e.target.value }));
          }}
        />
      </label>
    </div>
    <div className="grid gap-3 sm:grid-cols-2">
      <label htmlFor="opt-menu-label" className="block text-xs font-medium text-zinc-700">
        <span>{__("Sidebar menu label *")}</span>
        <input
          id="opt-menu-label" type="text"
          required
          maxLength={100} disabled={!canEditForm || busy} className={INPUT_CLASS} value={form.menu_label}
          onChange={e => onChangeForm(prev => ({ ...prev, menu_label: e.target.value }))}
        />
      </label>
      <label htmlFor="opt-parent-menu" className="block text-xs font-medium text-zinc-700">
        <span>{__("Parent menu group")}</span>
        <select
          id="opt-parent-menu" disabled={!canEditForm || busy}
          className={INPUT_CLASS} value={form.parent_menu}
          onChange={e => onChangeForm(prev => ({ ...prev, parent_menu: e.target.value as OptionsPageParentMenu }))}
        >
          <option value="settings">{__("System -> Settings")}</option>
          <option value="content">{__("Content")}</option>
          <option value="appearance">{__("Appearance -> Customize Studio")}</option>
          <option value="system">{__("System")}</option>
          <option value="top_level">{__("Top-level sidebar section")}</option>
        </select>
        {form.parent_menu === 'appearance' && (
          <span className="mt-1 block text-[11px] font-normal text-zinc-500">
            {__("Opens inside Customize Studio with live preview for Admins; Editors use the standalone form.")}
          </span>
        )}
      </label>
    </div>
    <div className="grid gap-3 sm:grid-cols-2">
      <label htmlFor="opt-min-role" className="block text-xs font-medium text-zinc-700">
        <span>{__("Minimum edit role")}</span>
        <select
          id="opt-min-role" disabled={!canEditForm || busy}
          className={INPUT_CLASS} value={form.min_edit_role}
          onChange={e => onChangeForm(prev => ({ ...prev, min_edit_role: e.target.value as FieldRole }))}
        >
          <option value="admin">{__("Admin only")}</option>
          <option value="editor">{__("Editor & Admin")}</option>
        </select>
      </label>
      <label htmlFor="opt-menu-pos" className="block text-xs font-medium text-zinc-700">
        <span>{__("Menu position")}</span>
        <input
          id="opt-menu-pos" type="number"
          min={0} max={1000} disabled={!canEditForm || busy} className={INPUT_CLASS} value={menuPosText}
          onChange={e => {
            const raw = e.target.value;
            onMenuPosTextChange(raw);
            if (raw.trim() !== '' && Number.isFinite(Number(raw))) {
              onChangeForm(prev => ({
                ...prev,
                menu_position: Math.max(0, Math.min(1000, Math.trunc(Number(raw)))),
              }));
            }
          }}
          onBlur={() => onMenuPosTextChange(String(form.menu_position))}
        />
      </label>
    </div>
    <IconPickerControl
      field={{ key: 'options_menu_icon', type: 'icon', label: __("Menu icon") }}
      value={form.menu_icon} disabled={!canEditForm || busy}
      onChange={menu_icon => onChangeForm(prev => ({ ...prev, menu_icon }))}
    />
    <label htmlFor="opt-description" className="block text-xs font-medium text-zinc-700">
      <span>{__("Description")}</span>
      <textarea
        id="opt-description" rows={2}
        maxLength={400} disabled={!canEditForm || busy}
        className="mt-1 w-full rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50"
        value={form.description} onChange={e => onChangeForm(prev => ({ ...prev, description: e.target.value }))}
      />
    </label>
    {activeDef && activeDef.owner.kind !== 'user' && (
      <AdminAlert tone="warning">
        {__("This options page is provider-managed. Only its assigned field group values can be edited.")}
      </AdminAlert>
    )}
    <div className="flex flex-wrap gap-2">
      <AdminButton
        type="submit" variant="primary"
        loading={busy} disabled={!canEditForm || !csrfToken || (!isNew && !dirty)}
      >
        {busy ? __("Saving…") : __("Save options page")}
      </AdminButton>
      {onDiscard && (
        <AdminButton
          type="button"
          variant="secondary"
          disabled={busy || !dirty}
          onClick={onDiscard}
        >
          {__("Discard changes")}
        </AdminButton>
      )}
      <AdminButton
        type="button" variant="secondary"
        disabled={busy} onClick={onClose}
      >
        {__("Close")}
      </AdminButton>
    </div>
  </form>
  );
};

import React from 'react';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import type { FieldAcl, FieldSpec } from '../../fields/types.ts';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { __ } from '../../i18n/index.tsx';
import type {
  EditorRegion,
  FieldGroupDomain,
  FieldGroupLabelPlacement,
  FieldGroupPresentation,
  FieldGroupStyle,
} from '../content/types.ts';

interface FieldGroupPresentationPanelProps {
  presentation: FieldGroupPresentation;
  orderInput: string;
  disabled: boolean;
  onChangePresentation: (updater: (prev: FieldGroupPresentation) => FieldGroupPresentation) => void;
  onChangeOrderInput: (raw: string) => void;
}

export const FieldGroupPresentationPanel: React.FC<FieldGroupPresentationPanelProps> = ({
  presentation,
  orderInput,
  disabled,
  onChangePresentation,
  onChangeOrderInput,
}) => (
  <AdminSubPanel as="fieldset" className="space-y-3">
    <legend className="sr-only">{__("Group presentation settings")}</legend>
    <p className="text-xs font-semibold uppercase tracking-wide text-zinc-700" aria-hidden="true">
      {__("Group presentation settings")}
    </p>
    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
      <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
        <span>{__("Editor region")}</span>
        <select
          className={ADMIN_CONTROL_CLASS}
          value={presentation.region}
          disabled={disabled}
          onChange={e => onChangePresentation(p => ({ ...p, region: e.target.value as EditorRegion }))}
        >
          <option value="main_top">{enumLabel('main_top')}</option>
          <option value="main_primary">{enumLabel('main_primary')}</option>
          <option value="main_bottom">{enumLabel('main_bottom')}</option>
          <option value="sidebar">{enumLabel('sidebar')}</option>
        </select>
      </label>
      <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
        <span>{__("Order (-1000..1000)")}</span>
        <input
          type="number"
          min={-1000}
          max={1000}
          className={ADMIN_CONTROL_CLASS}
          value={orderInput}
          disabled={disabled}
          onChange={e => {
            const raw = e.target.value;
            onChangeOrderInput(raw);
            if (raw.trim() !== '' && Number.isFinite(Number(raw))) {
              onChangePresentation(p => ({ ...p, order: Math.max(-1000, Math.min(1000, Math.trunc(Number(raw)))) }));
            }
          }}
          onBlur={() => {
            if (orderInput.trim() === '' || !Number.isFinite(Number(orderInput))) {
              onChangeOrderInput(String(presentation.order));
            }
          }}
        />
      </label>
      <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
        <span>{__("Box style")}</span>
        <select
          className={ADMIN_CONTROL_CLASS}
          value={presentation.style}
          disabled={disabled}
          onChange={e => onChangePresentation(p => ({ ...p, style: e.target.value as FieldGroupStyle }))}
        >
          <option value="card">{__("Card (Standard)")}</option>
          <option value="seamless">{__("Seamless (No box)")}</option>
        </select>
      </label>
      <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
        <span>{__("Label placement")}</span>
        <select
          className={ADMIN_CONTROL_CLASS}
          value={presentation.label_placement}
          disabled={disabled}
          onChange={e => onChangePresentation(p => ({ ...p, label_placement: e.target.value as FieldGroupLabelPlacement }))}
        >
          <option value="top">{__("Top aligned")}</option>
          <option value="left">{__("Left aligned")}</option>
        </select>
      </label>
    </div>
    <div className="flex flex-wrap gap-4 text-xs text-zinc-800">
      <label className="inline-flex items-center gap-2">
        <input
          type="checkbox"
          className={ADMIN_CHECKBOX_CLASS}
          checked={presentation.collapsible}
          disabled={disabled}
          onChange={e => onChangePresentation(p => ({ ...p, collapsible: e.target.checked }))}
        />
        <span>{__("Collapsible panel")}</span>
      </label>
      <label className="inline-flex items-center gap-2">
        <input
          type="checkbox"
          className={ADMIN_CHECKBOX_CLASS}
          checked={presentation.collapsed_by_default}
          disabled={disabled}
          onChange={e => onChangePresentation(p => ({ ...p, collapsed_by_default: e.target.checked }))}
        />
        <span>{__("Collapsed by default")}</span>
      </label>
    </div>
  </AdminSubPanel>
);

interface FieldPresentationTabProps {
  field: FieldSpec;
  domain: FieldGroupDomain;
  depth: number;
  isUiOnly: boolean;
  adminOnlyLocation: boolean;
  disabled?: boolean;
  onUpdate: (patch: Partial<FieldSpec>) => void;
  onUpdateAcl: (patch: Partial<FieldAcl>) => void;
}

export const FieldPresentationTab: React.FC<FieldPresentationTabProps> = ({
  field,
  domain,
  depth,
  isUiOnly,
  adminOnlyLocation,
  disabled = false,
  onUpdate,
  onUpdateAcl,
}) => (
  <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
    <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
      <span>{__("Grid width (%)")}</span>
      <select
        className={ADMIN_CONTROL_CLASS}
        value={field.width ?? 100}
        disabled={disabled}
        onChange={e => onUpdate({ width: Number(e.target.value) as FieldSpec['width'] })}
      >
        {[100, 75, 66, 50, 33, 25].map(w => (
          <option key={w} value={w}>{w}%</option>
        ))}
      </select>
    </label>
    {!isUiOnly && (
      <>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("CSS custom var")}</span>
          <input
            type="text"
            className={`${ADMIN_CONTROL_CLASS} font-mono`}
            value={field.css_var ?? ''}
            disabled={disabled}
            onChange={e => onUpdate({ css_var: e.target.value || undefined })}
          />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Role access (View / Edit)")}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            value={`${field.acl?.min_view_role ?? 'editor'}:${field.acl?.min_edit_role ?? 'editor'}`}
            disabled={disabled}
            onChange={e => {
              const [v, ed] = e.target.value.split(':') as ['editor' | 'admin', 'editor' | 'admin'];
              if (v === 'admin') {
                onUpdate({
                  ...(domain === 'options_page' && depth === 0 ? { public: false } : {}),
                  acl: { min_view_role: v, min_edit_role: ed, public_exposure: 'private' },
                });
              } else {
                onUpdateAcl({ min_view_role: v, min_edit_role: ed });
              }
            }}
          >
            <option value="editor:editor">{__("Editor views & edits")}</option>
            <option value="editor:admin">{__("Editor views, Admin edits")}</option>
            <option value="admin:admin">{__("Admin only")}</option>
          </select>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
          <span>{__("Public hydration exposure")}</span>
          <select
            className={ADMIN_CONTROL_CLASS}
            value={
              domain === 'options_page' && depth === 0
                ? (field.public ? 'public' : 'private')
                : (field.acl?.public_exposure ?? 'public')
            }
            disabled={disabled || adminOnlyLocation}
            onChange={e => {
              const exp = e.target.value as 'public' | 'private';
              if (domain === 'options_page' && depth === 0) {
                onUpdate({
                  public: exp === 'public',
                  acl: {
                    min_view_role: exp === 'public' ? 'editor' : (field.acl?.min_view_role ?? 'editor'),
                    min_edit_role: field.acl?.min_edit_role ?? 'editor',
                    public_exposure: exp,
                  },
                });
              } else {
                onUpdateAcl({ public_exposure: exp });
              }
            }}
          >
            <option value="public">{__("Public (rendered in themes)")}</option>
            <option value="private">{__("Private (Admin/Editor only)")}</option>
          </select>
        </label>
        <div className="flex flex-wrap items-center gap-3 self-end pb-1 text-xs text-zinc-700 sm:col-span-2">
          <label className="inline-flex items-center gap-1.5">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              checked={Boolean(field.show_in_list)}
              disabled={disabled || domain !== 'content' || depth > 0}
              onChange={e => onUpdate({ show_in_list: e.target.checked })}
            />
            <span>{__("Show in list column")}</span>
          </label>
          <label className="inline-flex items-center gap-1.5">
            <input
              type="checkbox"
              className={ADMIN_CHECKBOX_CLASS}
              checked={Boolean(field.translatable)}
              disabled={disabled || domain !== 'options_page' || depth > 0}
              onChange={e => onUpdate({ translatable: e.target.checked })}
            />
            <span>{__("Translatable (multilingual)")}</span>
          </label>
        </div>
      </>
    )}
  </div>
);

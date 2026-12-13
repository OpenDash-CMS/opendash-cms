import React, { useState } from 'react';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { __, useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import type { EffectiveEditorConfigProjection, LayoutFieldSubgroup } from './types.ts';

interface EditorLayoutSubgroupsProps {
  panelId: string;
  subgroups: LayoutFieldSubgroup[];
  panelFieldKeys: string[];
  effectiveCfg: EffectiveEditorConfigProjection | null;
  newTitle: string;
  movedNotice?: string;
  disabled?: boolean;
  onChangeNewTitle: (value: string) => void;
  onAddSubgroup: () => void;
  onRenameSubgroup: (subgroupId: string, nextTitle: string) => void;
  onMoveSubgroup: (subgroupId: string, delta: -1 | 1) => void;
  onRemoveSubgroup: (subgroupId: string) => void;
  onToggleField: (subgroupId: string, fieldKey: string, checked: boolean) => void;
}

export const EditorLayoutSubgroups: React.FC<EditorLayoutSubgroupsProps> = ({
  panelId,
  subgroups,
  panelFieldKeys,
  effectiveCfg,
  newTitle,
  movedNotice,
  disabled = false,
  onChangeNewTitle,
  onAddSubgroup,
  onRenameSubgroup,
  onMoveSubgroup,
  onRemoveSubgroup,
  onToggleField,
}) => {
  useI18n();
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState('');

  const beginRename = (sg: LayoutFieldSubgroup) => {
    setRenamingId(sg.subgroup_id);
    setRenameDraft(sg.title);
  };

  const commitRename = (subgroupId: string) => {
    const trimmed = renameDraft.trim();
    if (trimmed) onRenameSubgroup(subgroupId, trimmed);
    setRenamingId(null);
    setRenameDraft('');
  };

  return (
    <AdminSubPanel divider={false} className="space-y-2.5 pt-2" data-testid={`subgroups-panel-${panelId}`}>
      <div className="flex flex-wrap items-center gap-2">
        <input
          type="text"
          className={`${ADMIN_CONTROL_CLASS} min-w-[140px] flex-1 text-xs`}
          placeholder={__("New subgroup title…")}
          aria-label={__("New subgroup title")}
          value={newTitle}
          maxLength={80}
          disabled={disabled}
          onChange={e => onChangeNewTitle(e.target.value)}
        />
        <AdminButton
          type="button"
          variant="secondary"
          size="sm"
          disabled={disabled || !newTitle.trim()}
          onClick={onAddSubgroup}
        >
          {__("+ Add subgroup")}
        </AdminButton>
      </div>

      {movedNotice && (
        <p role="status" className="text-[11px] font-medium text-amber-800">
          {movedNotice}
        </p>
      )}

      {subgroups.map((sg, sgIdx) => {
        const isRenaming = renamingId === sg.subgroup_id;
        return (
          <div key={sg.subgroup_id} className="space-y-2 rounded-md border border-zinc-200 bg-white p-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              {isRenaming ? (
                <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
                  <input
                    type="text"
                    className={`${ADMIN_CONTROL_CLASS} h-8 min-w-[120px] flex-1 text-xs`}
                    aria-label={__("Rename subgroup")}
                    value={renameDraft}
                    maxLength={80}
                    disabled={disabled}
                    onChange={e => setRenameDraft(e.target.value)}
                  />
                  <AdminButton
                    type="button"
                    variant="primary"
                    size="sm"
                    disabled={disabled || !renameDraft.trim()}
                    onClick={() => commitRename(sg.subgroup_id)}
                  >
                    {__("Apply")}
                  </AdminButton>
                  <AdminButton
                    type="button"
                    variant="secondary"
                    size="sm"
                    disabled={disabled}
                    onClick={() => setRenamingId(null)}
                  >
                    {__("Cancel")}
                  </AdminButton>
                </div>
              ) : (
                <span className="font-semibold text-zinc-800">{metadataLabel(sg, 'title', sg.title)}</span>
              )}
              <div className="flex flex-wrap items-center gap-1">
                {!isRenaming && (
                  <AdminButton
                    type="button"
                    variant="secondary"
                    size="sm"
                    disabled={disabled}
                    onClick={() => beginRename(sg)}
                  >
                    {__("Rename")}
                  </AdminButton>
                )}
                <AdminButton
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={disabled || sgIdx === 0}
                  aria-label={__("Move subgroup {{value1}} up", { value1: sg.title })}
                  onClick={() => onMoveSubgroup(sg.subgroup_id, -1)}
                >
                  ↑
                </AdminButton>
                <AdminButton
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={disabled || sgIdx === subgroups.length - 1}
                  aria-label={__("Move subgroup {{value1}} down", { value1: sg.title })}
                  onClick={() => onMoveSubgroup(sg.subgroup_id, 1)}
                >
                  ↓
                </AdminButton>
                <AdminButton
                  type="button"
                  variant="danger"
                  size="sm"
                  disabled={disabled}
                  onClick={() => onRemoveSubgroup(sg.subgroup_id)}
                >
                  {__("Remove subgroup")}
                </AdminButton>
              </div>
            </div>

            {panelFieldKeys.length === 0 ? (
              <p className="text-[11px] text-zinc-500">{__("No active fields available to assign.")}</p>
            ) : (
              <div className="flex flex-wrap gap-2">
                {panelFieldKeys.map(fk => {
                  const fieldLabel = effectiveCfg?.effective_fields[fk]?.definition.label ?? fk;
                  return (
                    <label
                      key={fk}
                      className="inline-flex items-center gap-1.5 rounded-md border border-zinc-200 bg-zinc-50 px-2 py-1 text-[11px] text-zinc-700"
                    >
                      <input
                        type="checkbox"
                        checked={sg.field_keys.includes(fk)}
                        disabled={disabled}
                        className={ADMIN_CHECKBOX_CLASS}
                        onChange={e => onToggleField(sg.subgroup_id, fk, e.target.checked)}
                      />
                      <span>{fieldLabel} ({fk})</span>
                    </label>
                  );
                })}
              </div>
            )}
          </div>
        );
      })}
    </AdminSubPanel>
  );
};

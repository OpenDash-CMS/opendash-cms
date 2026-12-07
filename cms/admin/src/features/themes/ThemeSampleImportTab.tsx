import React, { useEffect, useState } from 'react';
import {
  dryRunSampleImport,
  executeSampleImport,
  type ImportExecutionOutcome,
  type ImportPlan,
  type SampleGroup,
} from '../../api/themes.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  AdminAlert,
  AdminButton,
  AdminEmptyState,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { ThemeBlueprintImportSection } from './ThemeBlueprintImportSection.tsx';
import { sampleGroupLabel, ThemeImportDryRunPreview } from './ThemeImportDryRunPreview.tsx';

export interface ThemeSampleImportTabProps {
  activeThemeKey: string | null;
  csrfToken: string | null;
  busy: boolean;
  setBusy: (busy: boolean) => void;
  onError: (message: string) => void;
  onBlueprintApplied: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

const SAMPLE_GROUPS: SampleGroup[] = ['pages', 'menus', 'media', 'settings'];

export const ThemeSampleImportTab: React.FC<ThemeSampleImportTabProps> = ({
  activeThemeKey,
  csrfToken,
  busy,
  setBusy,
  onError,
  onBlueprintApplied,
  onApiError,
}) => {
  const { __ } = useI18n();
  const [sampleGroups, setSampleGroups] = useState<SampleGroup[]>(['pages', 'menus', 'media', 'settings']);
  const [importPlan, setImportPlan] = useState<ImportPlan | null>(null);
  const [ackPublic, setAckPublic] = useState(false);
  const [importOutcome, setImportOutcome] = useState<ImportExecutionOutcome | null>(null);

  useEffect(() => {
    setImportPlan(null);
    setImportOutcome(null);
    setAckPublic(false);
  }, [activeThemeKey]);

  return (
    <div className="space-y-5">
      {activeThemeKey ? (
        <AdminSubPanel as="section" className="space-y-3" data-testid="sample-import-box">
          <div>
            <h3 className="text-base font-semibold text-zinc-950">
              {__('Selective sample data import')}
            </h3>
            <p className="mt-0.5 text-xs text-zinc-600">
              {__('Preview and import sample pages, menus, media, and settings bundled with the active theme.')}
            </p>
          </div>
          <div className="flex flex-wrap gap-3 text-sm text-zinc-700">
            {SAMPLE_GROUPS.map(g => (
              <label key={g} className="inline-flex items-center gap-1.5">
                <input
                  type="checkbox"
                  className={ADMIN_CHECKBOX_CLASS}
                  checked={sampleGroups.includes(g)}
                  disabled={busy}
                  onChange={e => {
                    setImportPlan(null);
                    setImportOutcome(null);
                    setSampleGroups(prev => (e.target.checked ? [...prev, g] : prev.filter(x => x !== g)));
                  }}
                />
                <span>{sampleGroupLabel(g, __)}</span>
              </label>
            ))}
          </div>
          <div className="flex flex-wrap gap-2">
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={!csrfToken || busy || sampleGroups.length === 0}
              onClick={() => {
                if (!activeThemeKey || !csrfToken) return;
                setBusy(true);
                onError('');
                setImportOutcome(null);
                void dryRunSampleImport(activeThemeKey, sampleGroups, csrfToken)
                  .then(plan => {
                    setImportPlan(plan);
                    setAckPublic(false);
                  })
                  .catch(cause => onError(cause instanceof Error ? cause.message : __('Dry run failed.')))
                  .finally(() => setBusy(false));
              }}
            >
              {__('Preview (dry run)')}
            </AdminButton>
            {importPlan && (
              <AdminButton
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => {
                  setImportPlan(null);
                  setAckPublic(false);
                }}
              >
                {__('Cancel preview')}
              </AdminButton>
            )}
            {importPlan && (
              <AdminButton
                variant="primary"
                size="sm"
                disabled={!csrfToken || busy || (importPlan.requires_public_ack && !ackPublic)}
                onClick={() => {
                  if (!activeThemeKey || !csrfToken) return;
                  setBusy(true);
                  onError('');
                  void executeSampleImport(activeThemeKey, importPlan, ackPublic, csrfToken)
                    .then(out => {
                      setImportOutcome(out);
                      setImportPlan(null);
                    })
                    .catch(cause => onError(cause instanceof Error ? cause.message : __('Import failed.')))
                    .finally(() => setBusy(false));
                }}
              >
                {__('Import sample data')}
              </AdminButton>
            )}
          </div>
          {importPlan && (
            <div className="space-y-2 rounded-lg border border-zinc-200 bg-zinc-50/70 p-3 text-xs text-zinc-700">
              <p>
                {importPlan.items.length} {__('items')}
              </p>
              <ThemeImportDryRunPreview plan={importPlan} />
              {importPlan.unselected_dependencies.length > 0 && (
                <p className="text-amber-800">
                  {__('Missing dependency groups:')}{' '}
                  {importPlan.unselected_dependencies
                    .map(d => `${sampleGroupLabel(d.required_group, __)}:${d.object_key}`)
                    .join(', ')}
                </p>
              )}
              {importPlan.requires_public_ack && (
                <label className="flex items-start gap-2 text-amber-900">
                  <input
                    type="checkbox"
                    className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                    checked={ackPublic}
                    disabled={busy}
                    onChange={e => setAckPublic(e.target.checked)}
                  />
                  <span>{__('I confirm that changes to menus/options affect the public site.')}</span>
                </label>
              )}
            </div>
          )}
          {importOutcome && (
            <AdminAlert tone="success">
              {__('Imported:')} {importOutcome.created.length} {__('· Skipped:')} {importOutcome.skipped.length}
            </AdminAlert>
          )}
        </AdminSubPanel>
      ) : (
        <AdminEmptyState>
          {__('Activate a theme to run selective sample data import.')}
        </AdminEmptyState>
      )}

      <ThemeBlueprintImportSection
        csrfToken={csrfToken}
        activeThemeId={activeThemeKey}
        onBlueprintApplied={onBlueprintApplied}
        onApiError={onApiError}
      />
    </div>
  );
};

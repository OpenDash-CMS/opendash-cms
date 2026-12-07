import type { PatternRecord } from '../../api/patterns.ts';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { formatSiteDateTime } from '../../i18n/format.ts';
import { __ } from '../../i18n/index.tsx';
import { isPlainLeftClick } from '../../shell/router.ts';
import { singleEditHashForEntry } from '../editor/singleEditHelpers.ts';

interface PatternEditorSidebarProps {
  isNew: boolean;
  current: PatternRecord | null;
  canWrite: boolean;
  loading: boolean;
  saving: boolean;
  duplicating: boolean;
  exporting: boolean;
  dirty: boolean;
  hasJsonError: boolean;
  onCreate: (openInStudio: boolean) => void;
  onSave: () => void;
  onDiscard: () => void;
  onDuplicate: () => void;
  onExportCloudZip: () => void;
  onDelete: () => void;
  onNavigateHash: (hash: string) => void;
}

export function PatternEditorSidebar({
  isNew, current, canWrite, loading, saving, duplicating, exporting, dirty,
  hasJsonError, onCreate, onSave, onDiscard, onDuplicate, onExportCloudZip,
  onDelete, onNavigateHash,
}: PatternEditorSidebarProps) {
  const refs = current?.referencing_entries ?? [];
  return (
    <aside className="min-w-0 space-y-5 xl:col-span-4">
      <section className="space-y-4 rounded-xl border border-zinc-200 bg-white p-5">
        <h3 className="text-base font-semibold text-zinc-950">{__("Status & Actions")}</h3>
        {current ? (
          <div className="space-y-1 text-xs text-zinc-600">
            <p className="font-mono text-zinc-800">{__("Pattern #{{id}} · v{{version}}", { id: current.id, version: current.version })}</p>
            <p>{__("Updated")}: {formatSiteDateTime(current.updated_at)}</p>
          </div>
        ) : (
          <p className="text-xs text-zinc-600">
            {__("Create this pattern to unlock live preview and referencing tracking.")}
          </p>
        )}
        <div className="flex flex-col gap-2">
          {isNew ? (
            <>
              <AdminButton
                variant="primary"
                size="md"
                loading={saving}
                disabled={!canWrite || hasJsonError}
                data-testid="pattern-create-submit"
                onClick={() => onCreate(false)}
              >
                {saving ? __("Creating…") : __("Create pattern")}
              </AdminButton>
              <AdminButton
                variant="secondary"
                size="md"
                disabled={!canWrite || saving || hasJsonError}
                data-testid="pattern-create-studio"
                onClick={() => onCreate(true)}
              >
                {__("Create & open in Visual Studio")}
              </AdminButton>
            </>
          ) : (
            <>
              <AdminButton
                variant="primary"
                size="md"
                loading={saving}
                disabled={!canWrite || !dirty || hasJsonError || loading}
                data-testid="pattern-save-btn"
                onClick={onSave}
              >
                {saving ? __("Saving…") : __("Save changes")}
              </AdminButton>
              <p className="text-center text-[11px] text-zinc-500">{__("Shortcut: Ctrl/Cmd+S")}</p>
              <AdminButton
                variant="secondary"
                size="md"
                disabled={!dirty || saving || loading}
                data-testid="pattern-discard-btn"
                onClick={onDiscard}
              >
                {__("Discard changes")}
              </AdminButton>
              {current && (
                <>
                  <AdminButton
                    variant="secondary"
                    size="md"
                    disabled={saving || loading}
                    onClick={() => onNavigateHash(`#/studio/entry/pattern/${current.id}`)}
                  >
                    {__("Open in Visual Studio")}
                  </AdminButton>
                  <AdminButton
                    variant="secondary"
                    size="md"
                    loading={duplicating}
                    disabled={!canWrite || saving || loading}
                    data-testid="pattern-duplicate-btn"
                    onClick={onDuplicate}
                  >
                    {duplicating ? __("Duplicating…") : __("Duplicate pattern")}
                  </AdminButton>
                  <AdminButton
                    variant="secondary"
                    size="md"
                    loading={exporting}
                    disabled={!canWrite || saving || loading}
                    data-testid="pattern-export-zip-btn"
                    onClick={onExportCloudZip}
                  >
                    {exporting ? __("Exporting…") : __("Export Cloud ZIP")}
                  </AdminButton>
                  <AdminButton
                    variant="danger"
                    size="md"
                    disabled={!canWrite || saving || loading}
                    data-testid="pattern-delete-btn"
                    onClick={onDelete}
                  >
                    {__("Delete pattern")}
                  </AdminButton>
                </>
              )}
            </>
          )}
        </div>
      </section>

      {!isNew && current && (
        <section className="space-y-3 rounded-xl border border-zinc-200 bg-white p-5" data-testid="pattern-referenced-by">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-base font-semibold text-zinc-950">{__("Referenced by")}</h3>
            <AdminBadge tone={current.referencing_count > 0 ? 'success' : 'neutral'}>
              {current.referencing_count}
            </AdminBadge>
          </div>
          {refs.length === 0 ? (
            <p className="text-xs text-zinc-500">
              {__("Not referenced in any content yet. Insert it via the Reusable Pattern block in Visual Studio.")}
            </p>
          ) : (
            <ul className="divide-y divide-zinc-100">
              {refs.map(ref => {
                const href = singleEditHashForEntry(ref.type_key, ref.id);
                return (
                  <li key={`${ref.type_key}-${ref.id}`} className="py-2 first:pt-0 last:pb-0">
                    <a
                      href={href}
                      onClick={e => {
                        if (isPlainLeftClick(e)) {
                          e.preventDefault();
                          onNavigateHash(href);
                        }
                      }}
                      className="flex items-center justify-between gap-2 text-xs font-medium text-od-accent hover:underline"
                    >
                      <span className="truncate">{ref.title || `#${ref.id}`}</span>
                      <AdminBadge>{ref.type_key}</AdminBadge>
                    </a>
                  </li>
                );
              })}
            </ul>
          )}
          {current.referencing_count > refs.length && (
            <p className="text-[11px] text-zinc-500">
              {__("Showing first {{shown}} of {{total}} entries.", { shown: refs.length, total: current.referencing_count })}
            </p>
          )}
        </section>
      )}
    </aside>
  );
}

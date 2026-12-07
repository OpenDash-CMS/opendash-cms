import type { PatternRecord, ThemePatternItem } from '../../api/patterns.ts';
import type { BuilderDocument } from '../../builder/document.ts';
import {
  ADMIN_CONTROL_CLASS, AdminAlert, AdminBadge, AdminButton, AdminSubPanel,
  AdminTabPanel, AdminTabs, type AdminTabItem,
} from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import type { InlinePatternMode, PatternBlockSummaryItem } from './patternDocumentHelpers.ts';
import { PatternPreviewPane } from './PatternPreviewPane.tsx';

export type PatternEditorTabId = 'content' | 'json' | 'preview';

interface PatternContentSectionProps {
  isNew: boolean;
  current: PatternRecord | null;
  canWrite: boolean;
  loading: boolean;
  activeTab: PatternEditorTabId;
  onTabChange: (tab: PatternEditorTabId) => void;
  themeCatalog: ThemePatternItem[];
  selectedThemeKey: string;
  loadingStarter: boolean;
  onApplyThemeStarter: (key: string) => void;
  unfilteredHtmlEnabled: boolean;
  inlineMode: InlinePatternMode;
  inlineBlockKind: 'core/html' | 'core/text';
  onKindChange: (kind: 'core/html' | 'core/text') => void;
  inlineText: string;
  onInlineTextChange: (text: string) => void;
  blockSummary: PatternBlockSummaryItem[];
  jsonText: string;
  onJsonChange: (raw: string) => void;
  onFormatJson: () => void;
  parsedDoc: BuilderDocument | null;
  jsonError: string | null;
  csrfToken: string | null;
  onNavigateHash: (hash: string) => void;
  onApiError: (cause: unknown, message: string) => void;
}

const TEXTAREA_CLASS = 'w-full rounded-md border border-zinc-300 bg-white p-3 text-sm text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:outline-none focus-visible:outline-2 focus-visible:outline-od-accent disabled:bg-zinc-100 disabled:opacity-60';

export function PatternContentSection({
  isNew, current, canWrite, loading, activeTab, onTabChange, themeCatalog,
  selectedThemeKey, loadingStarter, onApplyThemeStarter, unfilteredHtmlEnabled,
  inlineMode, inlineBlockKind, onKindChange, inlineText, onInlineTextChange,
  blockSummary, jsonText, onJsonChange, onFormatJson, parsedDoc, jsonError,
  csrfToken, onNavigateHash, onApiError,
}: PatternContentSectionProps) {
  const editorTabs: AdminTabItem<PatternEditorTabId>[] = [
    { id: 'content', label: __("Content / HTML") },
    { id: 'json', label: __("Builder JSON"), badge: jsonError ? '!' : undefined, badgeTone: jsonError ? 'danger' : 'neutral' },
    ...(!isNew ? [{ id: 'preview' as const, label: __("Live Preview") }] : []),
  ];

  return (
    <section className="space-y-4 rounded-xl border border-zinc-200 bg-white p-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h3 className="text-base font-semibold text-zinc-950">{__("Pattern Content")}</h3>
        {isNew && themeCatalog.length > 0 && (
          <div className="flex flex-wrap items-center gap-2">
            <select
              aria-label={__("Start from Theme pattern")}
              className={ADMIN_CONTROL_CLASS}
              value={selectedThemeKey}
              disabled={loadingStarter || !canWrite}
              onChange={event => onApplyThemeStarter(event.target.value)}
            >
              <option value="">{__("Start from Theme pattern…")}</option>
              {themeCatalog.map(item => (
                <option key={item.key} value={item.key}>{metadataLabel(item, 'title', item.title)} ({item.category})</option>
              ))}
            </select>
          </div>
        )}
      </div>

      <AdminTabs
        tabs={editorTabs}
        activeId={activeTab}
        onChange={onTabChange}
        ariaLabel={__("Pattern editor views")}
        idPrefix="pattern-editor"
        testId="pattern-editor-tabs"
        wrap
      />

      <AdminTabPanel active={activeTab === 'content'} id="pattern-editor-panel-content" labelledBy="pattern-editor-tab-content" className="space-y-3">
        {!unfilteredHtmlEnabled && inlineMode !== 'complex' && (
          <AdminAlert tone="warning" data-testid="pattern-html-policy-warning">
            {__("Unfiltered HTML is currently restricted (policy or Recovery Safe Mode). Raw <script>, <style>, or inline event handlers will be sanitized on save.")}
          </AdminAlert>
        )}
        {inlineMode === 'complex' ? (
          <AdminSubPanel className="space-y-3" data-testid="pattern-complex-summary">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <p className="text-sm font-semibold text-zinc-950">
                  {__("Multi-block layout ({{count}} blocks)", { count: blockSummary.length })}
                </p>
                <p className="text-xs text-zinc-600">
                  {__("This pattern uses nested blocks. Edit it in Visual Studio or modify its Builder JSON directly.")}
                </p>
              </div>
              <div className="flex flex-wrap gap-2">
                {current && (
                  <AdminButton variant="primary" size="sm" onClick={() => onNavigateHash(`#/studio/entry/pattern/${current.id}`)}>
                    {__("Open in Visual Studio")}
                  </AdminButton>
                )}
                <AdminButton variant="secondary" size="sm" onClick={() => onTabChange('json')}>
                  {__("Edit Builder JSON")}
                </AdminButton>
              </div>
            </div>
            <ul className="space-y-1 text-xs text-zinc-700">
              {blockSummary.map(node => (
                <li key={node.id} style={{ paddingLeft: `${(node.depth - 1) * 14}px` }} className="flex items-center gap-2">
                  <span className="font-medium text-zinc-900">{metadataLabel(node, 'label', node.label)}</span>
                  <span className="font-mono text-[11px] text-zinc-500">{node.blockId}</span>
                </li>
              ))}
            </ul>
          </AdminSubPanel>
        ) : (
          <div className="space-y-3">
            {inlineMode === 'empty' ? (
              <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{__("Inline content block type")}</span>
                <select
                  aria-label={__("Inline content block type")}
                  className={ADMIN_CONTROL_CLASS}
                  value={inlineBlockKind}
                  disabled={!canWrite || loading}
                  onChange={event => onKindChange(event.target.value as 'core/html' | 'core/text')}
                >
                  <option value="core/html">{__("HTML code (core/html)")}</option>
                  <option value="core/text">{__("Rich text / safe HTML (core/text)")}</option>
                </select>
              </label>
            ) : (
              <div className="flex items-center gap-2 text-xs text-zinc-600">
                <span>{__("Editing single block:")}</span>
                <AdminBadge>{inlineMode === 'html' ? 'core/html' : 'core/text'}</AdminBadge>
              </div>
            )}
            <textarea
              aria-label={__("Pattern HTML or text content")}
              data-testid="pattern-inline-textarea"
              rows={12}
              className={`${TEXTAREA_CLASS} ${inlineBlockKind === 'core/html' || inlineMode === 'html' ? 'font-mono text-xs' : ''}`}
              value={inlineText}
              disabled={!canWrite || loading}
              placeholder={__("Enter HTML markup or text content for this pattern…")}
              onChange={event => onInlineTextChange(event.target.value)}
            />
          </div>
        )}
      </AdminTabPanel>

      <AdminTabPanel active={activeTab === 'json'} id="pattern-editor-panel-json" labelledBy="pattern-editor-tab-json" className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <AdminBadge tone={jsonError ? 'danger' : 'success'}>
            {jsonError ? __("Invalid Builder JSON") : __("Valid BuilderDocument v1")}
          </AdminBadge>
          <AdminButton variant="secondary" size="sm" disabled={!canWrite || loading} onClick={onFormatJson}>
            {__("Format JSON")}
          </AdminButton>
        </div>
        <textarea
          aria-label={__("Builder document JSON")}
          data-testid="pattern-json-textarea"
          rows={15}
          spellCheck={false}
          className={`${TEXTAREA_CLASS} font-mono text-xs`}
          value={jsonText}
          disabled={!canWrite || loading}
          onChange={event => onJsonChange(event.target.value)}
        />
        {jsonError && <AdminAlert tone="error" data-testid="pattern-json-error">{jsonError}</AdminAlert>}
      </AdminTabPanel>

      {!isNew && current && (
        <AdminTabPanel active={activeTab === 'preview'} id="pattern-editor-panel-preview" labelledBy="pattern-editor-tab-preview">
          <PatternPreviewPane
            active={activeTab === 'preview'}
            patternId={current.id}
            document={parsedDoc}
            jsonError={jsonError}
            csrfToken={csrfToken}
            onApiError={onApiError}
          />
        </AdminTabPanel>
      )}
    </section>
  );
}

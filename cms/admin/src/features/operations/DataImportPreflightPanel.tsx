import React from 'react';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { formatNumber } from '../../i18n/format.ts';
import type {
  DataImportJobDetailDto,
  ImportConflictMode,
  WxrRunOptions,
} from '../../api/dataImport.ts';
import { formatMediaBytes } from '../media/library/format.ts';

interface DataImportPreflightPanelProps {
  job: DataImportJobDetailDto;
  options: WxrRunOptions;
  busy: boolean;
  onChangeOptions: (next: WxrRunOptions) => void;
  onStart: () => void;
  onDiscard: () => void;
}

function formatPostKind(postType: string, __: (msgid: string) => string): string {
  if (postType === 'post') return __('Post');
  if (postType === 'page') return __('Page');
  if (postType === 'attachment') return __('Attachment');
  return postType;
}

function formatPlanAction(action: string, __: (msgid: string) => string): string {
  if (action === 'create') return __('Create');
  if (action === 'update') return __('Update mapped');
  if (action === 'skip') return __('Skip duplicate');
  return action;
}

export const DataImportPreflightPanel: React.FC<DataImportPreflightPanelProps> = ({
  job,
  options,
  busy,
  onChangeOptions,
  onStart,
  onDiscard,
}) => {
  const { __ } = useI18n();
  const report = job.preflight;
  if (!report) return null;

  const counts = report.counts;
  const siteHeading = report.site_title || job.source_scope;
  const sourceBaseUrl = report.base_site_url;
  const ignoredPairs = Object.entries(report.ignored_post_types);
  const hasCollisions = counts.unmapped_slug_collisions > 0 || counts.trashed_slug_collisions > 0;

  const updateBool = (key: keyof Omit<WxrRunOptions, 'conflict_mode'>) => (e: React.ChangeEvent<HTMLInputElement>) => {
    onChangeOptions({ ...options, [key]: e.target.checked });
  };

  const countItems = [
    { key: 'posts', text: __('Posts'), value: counts.posts },
    { key: 'pages', text: __('Pages'), value: counts.pages },
    { key: 'categories', text: __('Categories'), value: counts.categories },
    { key: 'tags', text: __('Tags'), value: counts.tags },
    { key: 'attachments', text: __('Attachments'), value: counts.attachments },
    { key: 'seo_entries', text: __('SEO entries'), value: counts.seo_entries },
    { key: 'mapped', text: __('Previously mapped'), value: counts.existing_mapped_entries },
  ];

  return (
    <AdminSubPanel as="section" className="mt-6 space-y-5" data-testid="data-import-preflight-panel">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <h3 className="m-0 text-base font-semibold text-zinc-950">
            {__('Preflight analysis')}
          </h3>
          <p className="mt-1 text-sm text-zinc-600">
            {siteHeading}
            {' · '}
            {job.original_filename}
            {' · '}
            {formatMediaBytes(job.file_bytes)}
            {sourceBaseUrl ? ` · ${sourceBaseUrl}` : ''}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <AdminBadge tone="neutral">{report.target_locale}</AdminBadge>
          <AdminBadge tone="neutral">{report.resolved_source_scope}</AdminBadge>
        </div>
      </div>

      <dl className="grid grid-cols-2 gap-x-6 gap-y-3 border-y border-zinc-200 py-3 sm:grid-cols-4 lg:grid-cols-7">
        {countItems.map((entry) => {
          const itemCaption = entry.text;
          return (
            <div key={entry.key}>
              <dt className="text-xs font-medium text-zinc-500">{itemCaption}</dt>
              <dd className="mt-0.5 text-lg font-semibold tabular-nums text-zinc-950">
                {formatNumber(entry.value)}
              </dd>
            </div>
          );
        })}
      </dl>

      {ignoredPairs.length > 0 && (
        <AdminAlert tone="warning">
          {__('Ignored custom post types (not imported in WordPress WXR Wave 1):')}{' '}
          {ignoredPairs.map(([cpt, qty]) => `${cpt} (${formatNumber(qty)})`).join(', ')}
        </AdminAlert>
      )}

      {hasCollisions && (
        <AdminAlert tone="warning">
          {__('Detected {{active}} unmapped slug collisions and {{trashed}} trashed slug collisions.', {
            active: formatNumber(counts.unmapped_slug_collisions),
            trashed: formatNumber(counts.trashed_slug_collisions),
          })}
        </AdminAlert>
      )}

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <div className="space-y-3">
          <h4 className="m-0 text-sm font-semibold text-zinc-900">
            {__('Import options')}
          </h4>

          <div>
            <label htmlFor="wxr-conflict-mode" className="mb-1 block text-xs font-medium text-zinc-700">
              {__('Existing item conflict policy')}
            </label>
            <select
              id="wxr-conflict-mode"
              className={ADMIN_CONTROL_CLASS}
              disabled={busy}
              value={options.conflict_mode}
              onChange={(e) => onChangeOptions({ ...options, conflict_mode: e.target.value as ImportConflictMode })}
            >
              <option value="upsert">{__('Upsert mapped entries and keep collision suffixes safe')}</option>
              <option value="skip">{__('Skip entries already mapped from this source')}</option>
            </select>
          </div>

          <div className="space-y-2 text-sm text-zinc-800">
            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.sideload_media}
                onChange={updateBool('sideload_media')}
              />
              <span>{__('Sideload WordPress attachments from source site and rewrite internal media URLs')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy || !options.sideload_media}
                checked={options.sideload_external_images}
                onChange={updateBool('sideload_external_images')}
              />
              <span>{__('Also sideload external remote image URLs referenced inside HTML bodies (opt-in)')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.generate_redirects}
                onChange={updateBool('generate_redirects')}
              />
              <span>{__('Generate 301 redirects when source WordPress URL path differs from OpenDash URL')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.preserve_publish_dates}
                onChange={updateBool('preserve_publish_dates')}
              />
              <span>{__('Preserve original WordPress GMT publication timestamps')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.strip_shortcodes}
                onChange={updateBool('strip_shortcodes')}
              />
              <span>{__('Strip unsupported WordPress block comments and bracket shortcodes')}</span>
            </label>

            <label className="flex items-start gap-2.5">
              <input
                type="checkbox"
                className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
                disabled={busy}
                checked={options.force_draft}
                onChange={updateBool('force_draft')}
              />
              <span>{__('Import all entries as drafts for manual editorial review before publishing')}</span>
            </label>
          </div>
        </div>

        <div className="space-y-3">
          <h4 className="m-0 text-sm font-semibold text-zinc-900">
            {__('Sample items preview')}
          </h4>
          {report.sample_items.length === 0 ? (
            <p className="text-sm text-zinc-500">
              {__('No posts or pages detected in this WXR file.')}
            </p>
          ) : (
            <div className="overflow-x-auto border-y border-zinc-200">
              <table className="min-w-full border-collapse text-left text-xs">
                <thead>
                  <tr className="border-b border-zinc-200 text-zinc-500">
                    <th className="py-2 pr-3 font-medium">{__('Type')}</th>
                    <th className="py-2 pr-3 font-medium">{__('Entry heading')}</th>
                    <th className="py-2 pr-3 font-medium">{__('Slug')}</th>
                    <th className="py-2 font-medium">{__('Action')}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-100">
                  {report.sample_items.map((sample) => {
                    const rowHeading = sample.title;
                    const rowSlug = sample.slug;
                    const rowKind = formatPostKind(sample.post_type, __);
                    const rowPlan = formatPlanAction(sample.action, __);
                    return (
                      <tr key={`${sample.post_type}-${sample.external_id}`}>
                        <td className="py-2 pr-3 text-zinc-600">{rowKind}</td>
                        <td className="max-w-[14rem] truncate py-2 pr-3 font-medium text-zinc-900">{rowHeading}</td>
                        <td className="py-2 pr-3 font-mono text-zinc-600">{rowSlug}</td>
                        <td className="py-2">
                          <AdminBadge tone="neutral">{rowPlan}</AdminBadge>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-end gap-2 border-t border-zinc-200 pt-4">
        <AdminButton
          variant="secondary"
          disabled={busy}
          data-testid="data-import-discard-btn"
          onClick={onDiscard}
        >
          {__('Discard staged file')}
        </AdminButton>
        <AdminButton
          variant="primary"
          loading={busy}
          disabled={busy}
          data-testid="data-import-start-btn"
          onClick={onStart}
        >
          {__('Start WordPress import')}
        </AdminButton>
      </div>
    </AdminSubPanel>
  );
};

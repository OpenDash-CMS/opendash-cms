import React from 'react';
import { useI18n } from '../i18n/index.tsx';
import type { BuilderDiagnostic } from '../api/builder.ts';
import type { TemplateDiagnostic } from '../api/client.ts';

interface DiagnosticsBannerProps {
  diagnostics?: BuilderDiagnostic[];
  templateDiagnostic?: TemplateDiagnostic | null;
}

export const DiagnosticsBanner: React.FC<DiagnosticsBannerProps> = ({
  diagnostics = [],
  templateDiagnostic = null,
}) => {
  const { __ } = useI18n();
  const bindingMessages: Record<string, string> = {
    binding_context: __('Select an entry with a linked category to preview these questions.'),
    binding_empty: __('This category has no questions yet.'),
    binding_schema: __('Check the public Repeater and field mappings.'),
    binding_data: __('No valid question and answer pairs were found.'),
    binding_budget: __('The category data exceeds the display limit.'),
  };
  if (diagnostics.length === 0 && !templateDiagnostic) return null;

  return (
    <div
      role="status"
      className="space-y-2 rounded-lg border border-amber-200 bg-amber-50 p-2.5 text-xs text-amber-900"
      data-testid="studio-diagnostics-banner"
    >
      {templateDiagnostic && (
        <div className="space-y-1 rounded border border-red-200 bg-red-50 p-2 text-red-900" data-testid="studio-template-diagnostic">
          <div className="font-semibold">
            {templateDiagnostic.file ?? __("Template")}
            {templateDiagnostic.line ? `:${templateDiagnostic.line}` : ''}
            {templateDiagnostic.column ? `:${templateDiagnostic.column}` : ''}
            {' — '}
            {templateDiagnostic.message}
          </div>
          {templateDiagnostic.snippet && (
            <pre className="overflow-x-auto rounded bg-white/80 p-1.5 font-mono text-[11px] text-red-950">
              {templateDiagnostic.snippet}
            </pre>
          )}
          {templateDiagnostic.hint && (
            <p className="text-[11px] text-red-800">{__("Hint:")} {templateDiagnostic.hint}</p>
          )}
        </div>
      )}
      {diagnostics.length > 0 && (
        <div>
          <strong>{__("Block diagnostics:")}</strong>
          <ul className="mt-1 list-disc space-y-1 pl-4">
            {diagnostics.map((d, idx) => (
              <li key={`${d.node_id}-${idx}`} data-diagnostic-code={d.code}>
                <span>
                  {d.file ? `${d.file}${d.line ? `:${d.line}` : ''}${d.column ? `:${d.column}` : ''} — ` : ''}
                  {d.node_id}:{' '}
                  {d.code === 'search_results_outside_search_route'
                    ? __("Search Results blocks only display items on the search route.")
                    : (bindingMessages[d.code] ?? d.message ?? d.code)}
                </span>
                {d.hint && <span className="block text-[11px] text-amber-800">{__("Hint:")} {d.hint}</span>}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
};

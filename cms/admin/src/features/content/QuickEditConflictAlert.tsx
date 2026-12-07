import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import type { ConflictDiff } from './quickEditConflictHelpers.ts';

interface QuickEditConflictAlertProps {
  diffs: ConflictDiff[];
  onRebase: () => void;
}

/** Stale-version 412 conflict summary with explicit server rebase action. */
export function QuickEditConflictAlert({ diffs, onRebase }: QuickEditConflictAlertProps) {
  return (
    <AdminAlert tone="warning" role="alert" data-testid="quick-edit-conflict-412" className="space-y-2 text-xs">
      <p className="font-semibold">{__('Entry or schema changed on the server (412)')}</p>
      <p>
        {__(
          'Your unsaved Quick Edit changes were preserved. Review the server differences below before explicitly rebasing and saving again.',
        )}
      </p>
      {diffs.length > 0 && (
        <ul className="list-disc space-y-0.5 pl-4" data-testid="quick-edit-conflict-diffs">
          {diffs.map(diff => (
            <li key={diff.field}>
              {__('{{field}}: server "{{server}}" vs your edit "{{yours}}"', {
                field: diff.field,
                server: diff.server,
                yours: diff.yours,
              })}
            </li>
          ))}
        </ul>
      )}
      <AdminButton
        type="button"
        size="sm"
        variant="primary"
        data-testid="quick-edit-rebase-btn"
        onClick={onRebase}
      >
        {__('Apply latest server version & keep my edits')}
      </AdminButton>
    </AdminAlert>
  );
}

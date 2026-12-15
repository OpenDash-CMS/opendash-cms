import { FieldPath } from '../fieldUiState.ts';
import { createContext, useId, type ReactNode } from 'react';
import { useFieldVariant } from '../fieldControlTheme.ts';

export const FieldDescription = createContext<string | undefined>(undefined);

export function FieldShell({ path, statePath = path, label, hint, error, className, leftLabel, children }: {
  path: string;
  statePath?: string;
  label: string;
  hint?: string | null;
  error?: string;
  className: string;
  leftLabel?: boolean;
  children: ReactNode;
}) {
  const id = useId();
  const describedBy = [hint && id + '-hint', error && id + '-error'].filter(Boolean).join(' ') || undefined;
  const content = <>
      <FieldPath.Provider value={statePath}>
        <FieldDescription.Provider value={describedBy}>{children}</FieldDescription.Provider>
      </FieldPath.Provider>
      {hint && <p id={id + '-hint'} className="od-field-instructions text-xs leading-snug text-zinc-600">{hint}</p>}
      {error && <p id={id + '-error'} role="alert" className="od-field-error text-xs font-medium text-rose-700">{error}</p>}
  </>;
  return (
    <div role="group" aria-label={label} aria-describedby={describedBy} aria-invalid={error ? true : undefined}
      className={'od-field-shell space-y-1 ' + className} data-density={useFieldVariant()}
      data-field-key={path} data-testid={'unified-field-' + path}>
      {leftLabel ? <div className="od-label-left space-y-1">{content}</div> : content}
    </div>
  );
};

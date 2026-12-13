import React, { useEffect, useId, useRef } from 'react';
import { AdminButton, type AdminButtonSize, type AdminButtonVariant } from './AdminPrimitives.tsx';
import { useI18n } from '../i18n/index.tsx';

export interface UploadFileButtonProps {
  id?: string;
  accept?: string;
  multiple?: boolean;
  disabled?: boolean;
  required?: boolean;
  buttonLabel: string;
  selectedFileName?: string | null;
  emptyLabel?: string;
  ariaLabel?: string;
  testId?: string;
  showFileName?: boolean;
  variant?: AdminButtonVariant;
  size?: AdminButtonSize;
  appearance?: 'button' | 'field';
  onChange: (event: React.ChangeEvent<HTMLInputElement>) => void;
}

export const UploadFileButton: React.FC<UploadFileButtonProps> = ({
  id,
  accept,
  multiple = false,
  disabled = false,
  required = false,
  buttonLabel,
  selectedFileName,
  emptyLabel,
  ariaLabel,
  testId,
  showFileName = true,
  variant = 'secondary',
  size = 'sm',
  appearance = 'button',
  onChange,
}) => {
  const { __ } = useI18n();
  const autoId = useId();
  const inputId = id ?? autoId;
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (selectedFileName === null && inputRef.current) {
      inputRef.current.value = '';
    }
  }, [selectedFileName]);

  const containerClass = appearance === 'field'
    ? 'flex w-full max-w-md items-center gap-3 rounded-md border border-zinc-300 bg-white p-1.5 pr-3 text-sm text-zinc-700 transition-colors hover:border-zinc-400 focus-within:border-od-accent focus-within:outline-2 focus-within:outline-od-accent'
    : 'flex flex-wrap items-center gap-2';

  return (
    <div className={containerClass}>
      <input
        ref={inputRef}
        id={inputId}
        type="file"
        accept={accept}
        multiple={multiple}
        disabled={disabled}
        required={required}
        aria-label={ariaLabel ?? buttonLabel}
        data-testid={testId}
        onChange={onChange}
        className="sr-only"
      />
      <AdminButton
        type="button"
        variant={variant}
        size={size}
        disabled={disabled}
        onClick={() => inputRef.current?.click()}
      >
        {buttonLabel}
      </AdminButton>
      {(showFileName || appearance === 'field') && (
        <span className="min-w-0 flex-1 max-w-xs truncate text-xs text-zinc-600" title={selectedFileName ?? undefined}>
          {selectedFileName || emptyLabel || __("No file selected")}
        </span>
      )}
    </div>
  );
};

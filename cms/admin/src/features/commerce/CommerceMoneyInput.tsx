import React, { useEffect, useState } from 'react';
import { ADMIN_CONTROL_CLASS } from '../../components/AdminPrimitives.tsx';
import { majorStrToMinor, minorToMajorStr } from './commerceLabels.ts';

interface CommerceMoneyInputProps {
  minorValue: number | null | undefined;
  decimals: number;
  allowEmpty?: boolean;
  disabled?: boolean;
  className?: string;
  placeholder?: string;
  testId?: string;
  onChangeMinor: (next: number | null) => void;
}

const formatDraft = (minor: number | null | undefined, decimals: number, allowEmpty: boolean): string => {
  if (minor == null) return allowEmpty ? '' : minorToMajorStr(0, decimals);
  return minorToMajorStr(minor, decimals);
};

export const CommerceMoneyInput: React.FC<CommerceMoneyInputProps> = ({
  minorValue,
  decimals,
  allowEmpty = false,
  disabled = false,
  className = ADMIN_CONTROL_CLASS,
  placeholder,
  testId,
  onChangeMinor,
}) => {
  const [focused, setFocused] = useState(false);
  const [draft, setDraft] = useState(() => formatDraft(minorValue, decimals, allowEmpty));

  useEffect(() => {
    if (!focused) {
      setDraft(formatDraft(minorValue, decimals, allowEmpty));
    }
  }, [minorValue, decimals, allowEmpty, focused]);

  const commitValue = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) {
      onChangeMinor(allowEmpty ? null : 0);
      return;
    }
    onChangeMinor(majorStrToMinor(trimmed, decimals));
  };

  return (
    <input
      type="number"
      min={0}
      step={decimals > 0 ? '0.01' : '1'}
      disabled={disabled}
      placeholder={placeholder}
      data-testid={testId}
      className={className}
      value={draft}
      onFocus={() => setFocused(true)}
      onBlur={() => {
        setFocused(false);
        commitValue(draft);
        setDraft(formatDraft(minorValue, decimals, allowEmpty));
      }}
      onChange={e => {
        const nextRaw = e.target.value;
        setDraft(nextRaw);
        commitValue(nextRaw);
      }}
    />
  );
};

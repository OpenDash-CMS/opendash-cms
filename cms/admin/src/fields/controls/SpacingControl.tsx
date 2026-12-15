import { metadataLabel } from '../../i18n/metadata.ts';
import React from 'react';
import { SpacingBoxControl } from '../widgets/index.ts';
import { useFieldVariant } from '../fieldControlTheme.ts';
import { parseSpacingBox } from '../spacingEdges.ts';
import type { FieldSpec, ResponsiveDotInfo, SpacingValue } from '../types.ts';

export const SpacingControl: React.FC<{
  field: FieldSpec;
  value: unknown;
  fallbackValue?: SpacingValue;
  disabled?: boolean;
  responsiveInfo?: ResponsiveDotInfo;
  onChange: (next: SpacingValue | undefined) => void;
}> = ({ field, value, fallbackValue, disabled = false, responsiveInfo, onChange }) => {
  const variant = useFieldVariant();
  const prop = field.property === 'margin' ? 'margin' : 'padding';
  const propPrefix = prop === 'margin' ? 'm' : 'p';
  const minVal = field.min ?? (prop === 'margin' ? -128 : 0);
  const maxVal = field.max ?? 256;
  const unit = field.unit ?? 'px';

  return (
    <SpacingBoxControl
      label={metadataLabel(field, 'label', field.label)}
      propPrefix={propPrefix}
      value={parseSpacingBox(value)}
      fallbackValue={fallbackValue}
      min={minVal}
      max={maxVal}
      unit={unit}
      allowTailwind={unit === 'px'}
      disabled={disabled}
      variant={variant}
      responsiveInfo={responsiveInfo}
      onChange={nextBox => onChange(nextBox ? parseSpacingBox(nextBox) : undefined)}
      testIdPrefix={`field-spacing-${field.key}`}
    />
  );
};

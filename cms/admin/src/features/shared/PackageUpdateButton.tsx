import React, { useState } from 'react';
import { type AdminButtonVariant } from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { updatePackage } from '../../api/packages.ts';

export const PackageUpdateButton: React.FC<{
  kind: 'theme' | 'plugin'; id: string; generation: number; csrfToken: string | null;
  disabled?: boolean; variant?: AdminButtonVariant; onUpdated: () => void; onError: (error: unknown) => void;
}> = ({ kind, id, generation, csrfToken, disabled, variant = 'secondary', onUpdated, onError }) => {
  const { __ } = useI18n();
  const [busy, setBusy] = useState(false);
  return <UploadFileButton accept=".zip,application/zip" buttonLabel={__('Update')} variant={variant}
    disabled={disabled || busy || !csrfToken || generation < 1} showFileName={false}
    testId={`update-${kind}-${id}`} onChange={event => {
      const file = event.target.files?.[0]; event.target.value = '';
      if (!file || !csrfToken || busy) return;
      setBusy(true);
      void updatePackage(kind, id, generation, file, csrfToken).then(onUpdated).catch(onError).finally(() => setBusy(false));
    }} />;
};

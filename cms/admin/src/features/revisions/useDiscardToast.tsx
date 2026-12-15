import { useCallback, useState } from 'react';
import { createPortal } from 'react-dom';
import { ToastBanner } from '../../components/ToastBanner.tsx';
import { useI18n } from '../../i18n/index.tsx';

/** The discard action belongs to one document. Other revision notices keep their original UI. */
export function useDiscardToast(scope: string) {
  const { __ } = useI18n();
  const [notice, setNotice] = useState<{ scope: string; sequence: number } | null>(null);
  const show = useCallback(() => {
    setNotice(prev => ({ scope, sequence: (prev?.sequence ?? 0) + 1 }));
  }, [scope]);
  const dismiss = useCallback(() => setNotice(null), []);
  const toast = notice?.scope === scope ? createPortal(
    <ToastBanner key={notice.sequence} id="autosave-discarded" tone="success" floating
      autoHideMs={3500} onDismiss={dismiss} message={__("Server autosave discarded.")} />,
    document.body,
  ) : null;
  return { show, toast };
}

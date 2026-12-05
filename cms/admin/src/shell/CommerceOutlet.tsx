import { useCallback, useEffect, useState } from 'react';
import { getCommerceSettings } from '../api/commerce.ts';
import type { AuthUser } from '../types.ts';
import type { ParsedRoute } from './router.ts';
import { CommerceProductsPage } from '../features/commerce/CommerceProductsPage.tsx';
import { CommerceOrdersPage } from '../features/commerce/CommerceOrdersPage.tsx';
import { CommerceOrderDetailPage } from '../features/commerce/CommerceOrderDetailPage.tsx';
import { CommerceDiscountsPage } from '../features/commerce/CommerceDiscountsPage.tsx';
import { CommerceSettingsPage } from '../features/commerce/CommerceSettingsPage.tsx';

export function useCommerceStatus(user: AuthUser | null) {
  const [commerceEnabled, setCommerceEnabled] = useState(false);

  const refreshCommerceStatus = useCallback(async () => {
    if (!user) {
      setCommerceEnabled(false);
      return;
    }
    try {
      const snap = await getCommerceSettings();
      setCommerceEnabled(Boolean(snap.enabled));
    } catch {
      setCommerceEnabled(false);
    }
  }, [user]);

  useEffect(() => {
    void refreshCommerceStatus();
  }, [refreshCommerceStatus]);

  return { commerceEnabled, refreshCommerceStatus };
}

export { CommerceSettingsPage } from '../features/commerce/CommerceSettingsPage.tsx';

interface CommerceOutletProps {
  route: ParsedRoute;
  user: AuthUser;
  csrfToken: string | null;
  onStatusChanged: () => void;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceOutlet: React.FC<CommerceOutletProps> = ({
  route,
  user,
  csrfToken,
  onStatusChanged,
  onNavigateHash,
  onApiError,
}) => {
  if (route.sub === 'orders') {
    return <CommerceOrdersPage onNavigateHash={onNavigateHash} onApiError={onApiError} />;
  }
  if (route.sub === 'order-detail' && route.entryId) {
    return (
      <CommerceOrderDetailPage
        orderId={route.entryId}
        isAdmin={user.role === 'admin'}
        csrfToken={csrfToken}
        onNavigateHash={onNavigateHash}
        onApiError={onApiError}
      />
    );
  }
  if (route.sub === 'discounts' && user.role === 'admin') {
    return <CommerceDiscountsPage csrfToken={csrfToken} onApiError={onApiError} />;
  }
  if (route.sub === 'settings' && user.role === 'admin') {
    return (
      <CommerceSettingsPage
        csrfToken={csrfToken}
        onStatusChanged={onStatusChanged}
        onApiError={onApiError}
      />
    );
  }
  return <CommerceProductsPage onNavigateHash={onNavigateHash} onApiError={onApiError} />;
};

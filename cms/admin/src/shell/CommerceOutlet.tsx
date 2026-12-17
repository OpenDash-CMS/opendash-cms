import { useCallback, useEffect, useState } from 'react';
import { getCommerceSettings } from '../api/commerce.ts';
import type { AdminLocaleState } from '../api/locales.ts';
import type { AuthUser } from '../types.ts';
import type { ParsedRoute } from './router.ts';
import { CommerceOverviewPage } from '../features/commerce/CommerceOverviewPage.tsx';
import { CommerceProductsPage } from '../features/commerce/CommerceProductsPage.tsx';
import { CommerceInventoryPage } from '../features/commerce/CommerceInventoryPage.tsx';
import { CommerceOrdersPage } from '../features/commerce/CommerceOrdersPage.tsx';
import { CommerceOrderDetailPage } from '../features/commerce/CommerceOrderDetailPage.tsx';
import { CommerceCustomersPage } from '../features/commerce/CommerceCustomersPage.tsx';
import { CommerceDiscountsPage } from '../features/commerce/CommerceDiscountsPage.tsx';
import { CommerceFlashSalesPage } from '../features/commerce/CommerceFlashSalesPage.tsx';
import { CommerceReviewsPage } from '../features/commerce/CommerceReviewsPage.tsx';
import { CommerceAttributesPage } from '../features/commerce/CommerceAttributesPage.tsx';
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
  localeState: AdminLocaleState;
  onSettingsDirty: (dirty: boolean) => void;
  onStatusChanged: () => void;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceOutlet: React.FC<CommerceOutletProps> = ({
  route,
  user,
  csrfToken,
  localeState,
  onSettingsDirty,
  onStatusChanged,
  onNavigateHash,
  onApiError,
}) => {
  const isAdmin = user.role === 'admin';
  if (route.sub === 'overview') {
    return <CommerceOverviewPage onNavigateHash={onNavigateHash} onApiError={onApiError} />;
  }
  if (route.sub === 'inventory') {
    return <CommerceInventoryPage csrfToken={csrfToken} onNavigateHash={onNavigateHash} onApiError={onApiError} />;
  }
  if (route.sub === 'customers' && isAdmin) {
    return <CommerceCustomersPage csrfToken={csrfToken} onNavigateHash={onNavigateHash} onApiError={onApiError} />;
  }
  if (route.sub === 'orders') {
    return <CommerceOrdersPage isAdmin={isAdmin} onNavigateHash={onNavigateHash} onApiError={onApiError} />;
  }
  if (route.sub === 'order-detail' && route.entryId) {
    return (
      <CommerceOrderDetailPage
        orderId={route.entryId}
        isAdmin={isAdmin}
        csrfToken={csrfToken}
        onNavigateHash={onNavigateHash}
        onApiError={onApiError}
      />
    );
  }
  if (route.sub === 'discounts' && isAdmin) {
    return <CommerceDiscountsPage csrfToken={csrfToken} onApiError={onApiError} />;
  }
  if (route.sub === 'flash-sales' && isAdmin) {
    return <CommerceFlashSalesPage csrfToken={csrfToken} onApiError={onApiError} />;
  }
  if (route.sub === 'reviews' && isAdmin) {
    return <CommerceReviewsPage csrfToken={csrfToken} onApiError={onApiError} />;
  }
  if (route.sub === 'attributes' && isAdmin) {
    return <CommerceAttributesPage csrfToken={csrfToken} localeState={localeState} onApiError={onApiError} />;
  }
  if (route.sub === 'settings' && isAdmin) {
    return (
      <CommerceSettingsPage
        context="commerce"
        initialTab={route.tab}
        csrfToken={csrfToken}
        localeState={localeState}
        onDirtyChange={onSettingsDirty}
        onStatusChanged={onStatusChanged}
        onNavigateHash={onNavigateHash}
        onApiError={onApiError}
      />
    );
  }
  return (
    <CommerceProductsPage
      csrfToken={csrfToken}
      isAdmin={isAdmin}
      onNavigateHash={onNavigateHash}
      onApiError={onApiError}
    />
  );
};

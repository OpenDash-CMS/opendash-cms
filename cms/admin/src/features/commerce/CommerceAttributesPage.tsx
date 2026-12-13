import React from 'react';
import { __ } from '../../i18n/index.tsx';
import type { AdminLocaleState } from '../../api/locales.ts';
import { AdminPageHeader } from '../../components/AdminPrimitives.tsx';
import { CommerceAttributes } from './CommerceAttributes.tsx';

interface CommerceAttributesPageProps {
  csrfToken: string | null;
  localeState?: AdminLocaleState;
  onApiError: (error: unknown, fallback: string) => void;
}

export const CommerceAttributesPage: React.FC<CommerceAttributesPageProps> = ({
  csrfToken,
  localeState,
  onApiError,
}) => (
  <div className="space-y-6" data-testid="commerce-attributes-page">
    <AdminPageHeader title={__('Product Attributes')} />
    <CommerceAttributes
      standalone
      csrfToken={csrfToken}
      localeState={localeState}
      commerceEnabled={true}
      onApiError={onApiError}
    />
  </div>
);

import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type SheetSecretUpdateMode = 'keep' | 'replace' | 'clear';

export interface ContactFormSheetConfigPublic {
  form_id: number;
  enabled: boolean;
  webhook_url: string;
  sheet_name: string;
  has_secret: boolean;
  version: number;
  updated_at: string | null;
}

export interface ContactFormSheetPutPayload {
  enabled: boolean;
  webhook_url: string;
  sheet_name: string;
  secret_update: {
    mode: SheetSecretUpdateMode;
    value?: string;
  };
}

export interface SheetDeliveryAttemptPublic {
  id: number;
  attempt_number: number;
  version: number;
  state: string;
  diagnostic_code: string | null;
  started_at: string | null;
  finished_at: string | null;
}

export function getContactFormSheet(
  formId: number,
  signal?: AbortSignal,
): Promise<ContactFormSheetConfigPublic> {
  return requestJson<ContactFormSheetConfigPublic>(`/api/admin/contact/forms/${formId}/sheet`, {
    signal,
    defaultErrorMessage: __("Could not load Google Sheets settings."),
  });
}

export function updateContactFormSheet(
  csrfToken: string | null,
  formId: number,
  version: number,
  payload: ContactFormSheetPutPayload,
): Promise<ContactFormSheetConfigPublic> {
  return requestJson<ContactFormSheetConfigPublic>(`/api/admin/contact/forms/${formId}/sheet`, {
    method: 'PUT',
    csrfToken,
    contentType: 'application/json',
    ifMatchVersion: version,
    body: JSON.stringify(payload),
    defaultErrorMessage: __("Could not save Google Sheets settings."),
  });
}

export function testContactFormSheet(
  csrfToken: string | null,
  formId: number,
): Promise<{ ok: boolean }> {
  return requestJson<{ ok: boolean }>(`/api/admin/contact/forms/${formId}/sheet/test`, {
    method: 'POST',
    csrfToken,
    contentType: 'application/json',
    body: '{}',
    defaultErrorMessage: __("Could not connect to Google Sheets."),
  });
}

export function syncContactSubmissionSheet(
  csrfToken: string | null,
  submissionId: number,
  version: number,
  acknowledgeDuplicateRisk: boolean,
): Promise<SheetDeliveryAttemptPublic> {
  return requestJson<SheetDeliveryAttemptPublic>(
    `/api/admin/contact/submissions/${submissionId}/sync-sheet`,
    {
      method: 'POST',
      csrfToken,
      contentType: 'application/json',
      ifMatchVersion: version,
      body: JSON.stringify({ acknowledge_duplicate_risk: acknowledgeDuplicateRisk }),
      defaultErrorMessage: __("Could not sync submission to Google Sheets."),
    },
  );
}

import { enumLabel } from '../../i18n/enumLabels.ts';
import { metadataLabel } from '../../i18n/metadata.ts';
import { useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';
import { getContactSubmission, type ContactSubmissionDetail } from '../../api/contact.ts';
import { notifyContactSubmission } from '../../api/smtp.ts';
import { mailProviderDisplayLabel } from './EmailProviderFields.tsx';
export function ContactMessageDetails({selectedSub,csrfToken,onUpdate,onChanged,onApiError}:{selectedSub:ContactSubmissionDetail;csrfToken:string|null;onUpdate:(v:ContactSubmissionDetail)=>void;onChanged:()=>Promise<void>;onApiError:(e:unknown)=>void}) {
const {__}=useI18n();
const [busy,setBusy]=useState(false), [ackDupRisk,setAckDupRisk]=useState(false), [error,setError]=useState('');
const reportError=(e:unknown,fallback:string)=>{setError(e instanceof Error?e.message:fallback);onApiError(e);};
const setSelectedSub=onUpdate;
const loadAll=onChanged;
return <div>{error&&<AdminAlert tone="error">{error}</AdminAlert>}
            <div className="mt-4 rounded border border-zinc-200 bg-zinc-50 p-3 text-sm">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <strong className="text-zinc-900">{__("Message details #{{id}}", { id: selectedSub.id })}</strong>
                <span className="text-xs text-zinc-500">{__("Email delivery status: {{state}}", { state: enumLabel(selectedSub.notification_state) })}</span>
              </div>
              <dl className="mt-2 space-y-1.5">
                {selectedSub.schema_snapshot.fields.map((field) => (
                  <div key={field.key} className="grid grid-cols-1 gap-1 sm:grid-cols-3 sm:gap-2">
                    <dt className="font-medium text-zinc-700">{metadataLabel(field, 'label', field.label)}</dt>
                    <dd className="whitespace-pre-wrap break-words text-zinc-900 sm:col-span-2">
                      {String(selectedSub.values[field.key] ?? '')}
                    </dd>
                  </div>
                ))}
              </dl>
              {selectedSub.notification_attempts.length > 0 && (
                <div className="mt-3 border-t border-zinc-200 pt-2">
                  <p className="text-xs font-semibold text-zinc-700">{__("Email notification history")}</p>
                  <ul className="mt-1 list-none space-y-1 pl-0 text-xs text-zinc-600">
                    {selectedSub.notification_attempts.map((att) => (
                      <li key={att.id}>
                        {__("Attempt #{{attempt}} ({{provider}}): {{state}}", {
                          attempt: att.attempt_number,
                          provider: mailProviderDisplayLabel(att.provider),
                          state: enumLabel(att.state),
                        })}
                        {att.diagnostic_code ? ` (${att.diagnostic_code})` : ''}
                      </li>
                    ))}
                  </ul>
                  {(() => {
                    const latest = selectedSub.notification_attempts[selectedSub.notification_attempts.length - 1];
                    const canRetry = latest && latest.state !== 'sent' && latest.state !== 'sending' && latest.attempt_number < 3;
                    if (!canRetry) return null;
                    return (
                      <div className="mt-2 flex flex-wrap items-center gap-2">
                        {latest.state === 'unknown' && (
                          <label className="flex items-center gap-1.5 text-xs text-amber-800">
                            <input
                              type="checkbox"
                              checked={ackDupRisk}
                              onChange={(e) => setAckDupRisk(e.target.checked)}
                            />{__("Acknowledge duplicate delivery risk (unknown)")}</label>
                        )}
                        <button
                          type="button"
                          disabled={busy || (latest.state === 'unknown' && !ackDupRisk)}
                          onClick={async () => {
                            setBusy(true);
                            try {
                              await notifyContactSubmission(csrfToken, selectedSub.id, latest.version, ackDupRisk);
                              const refreshed = await getContactSubmission(selectedSub.id);
                              setSelectedSub(refreshed);
                              setAckDupRisk(false);
                              await loadAll();
                            } catch (err) {
                              reportError(err, __("Could not resend email notification."));
                            } finally {
                              setBusy(false);
                            }
                          }}
                          className="rounded border border-zinc-300 bg-white px-2.5 py-1 text-xs font-medium text-zinc-700 hover:bg-zinc-100 disabled:opacity-50"
                        >{__("Resend email notification")}</button>
                      </div>
                    );
                  })()}
                </div>
              )}
            </div>
</div>;
}

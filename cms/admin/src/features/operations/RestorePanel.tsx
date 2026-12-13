import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { formatMediaBytes, formatMediaDate } from '../media/library/format.ts';
import { RestoreJobResult } from './RestoreJobResult.tsx';
import { __, useI18n } from '../../i18n/index.tsx';
import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  activateRecovery,
  createRestoreJob,
  getOperationJob,
  getRecoveryStatus,
  uploadRestoreArchive, listBackups, type BackupArtifactView,
  type OperationJob,
  type RecoveryStatus,
} from '../../api/operations.ts';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';

interface RestorePanelProps {
  csrfToken: string | null;
  onApiError: (error: unknown) => void;
}

function makeHexRequestId(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

export const RestorePanel: React.FC<RestorePanelProps> = ({ csrfToken, onApiError }) => {
  const { __, _x } = useI18n();
  const confirmAction = useAdminConfirm();
  const onErrorRef = useRef(onApiError); onErrorRef.current = onApiError;
  const [source, setSource] = useState<'server' | 'upload'>('server');
  const [artifacts, setArtifacts] = useState<BackupArtifactView[]>([]);
  const [artifactId, setArtifactId] = useState('');
  const [loading, setLoading] = useState(true);
  const [recovery, setRecovery] = useState<RecoveryStatus | null>(null);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [passphrase, setPassphrase] = useState('');
  const [reason, setReason] = useState('');
  const [activeJob, setActiveJob] = useState<OperationJob | null>(null);
  const [adminPassword, setAdminPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const jobRunning = Boolean(activeJob && ['queued', 'running'].includes(activeJob.state));
  const locked = busy || jobRunning;

  const loadRecoveryStatus = useCallback(async () => {
    setLoading(true);
    setErrorMsg(null);
    try {
      const [status, backups] = await Promise.all([getRecoveryStatus(), listBackups(100)]);
      setRecovery(status);
      setArtifacts(backups.artifacts);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : __("Could not load backups."));
      onErrorRef.current(err);
    } finally { setLoading(false); }
  }, []);

  useEffect(() => { void loadRecoveryStatus(); }, [loadRecoveryStatus]);

  useEffect(() => {
    if (!activeJob || !['queued', 'running'].includes(activeJob.state)) {
      return;
    }
    const timer = window.setInterval(() => {
      void getOperationJob(activeJob.id)
        .then((job) => {
          setActiveJob(job);
          if (job.state === 'succeeded') {
            setNotice(__("Successfully decrypted and rebuilt the restored site in a separate directory."));
          } else if (job.state === 'failed') {
            setErrorMsg(job.error_message || __("Restore failed."));
          }
        })
        .catch((err) => {
          setErrorMsg(err instanceof Error ? err.message : __("Lost connection while checking restore job status."));
          onErrorRef.current(err);
        });
    }, 1000);
    return () => window.clearInterval(timer);
  }, [activeJob]);

  const handleRestoreUploadAndRun = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || busy || jobRunning) return;
    if (source === 'upload' && !selectedFile) {
      setErrorMsg(__("Select an .odbackup.age file to restore."));
      return;
    }
    if (!passphrase) {
      setErrorMsg(__("Enter the backup decryption passphrase."));
      return;
    }
    if (source === 'server' && !artifacts.some(item => item.id === artifactId)) {
      setErrorMsg(__("Select a server backup to restore.")); return;
    }
    if (!await confirmAction(__("Restore this backup into a separate directory? The current site and the original backup will be retained."))) return;
    setBusy(true);
    setErrorMsg(null);
    setNotice(null);
    try {
      const restoreSource = source === 'server' ? { artifact_id: artifactId } : { upload_id: (await uploadRestoreArchive(csrfToken, selectedFile!)).upload_id };
      const job = await createRestoreJob(csrfToken, {
        ...restoreSource,
        passphrase,
        request_id: makeHexRequestId(),
        reason: reason.trim() || undefined,
      });
      setActiveJob(job);
      setPassphrase('');
      setNotice(__("Restore job {{value1}} accepted...", { value1: job.id.slice(0, 12) }));
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : __("Could not start the restore."));
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleActivate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!csrfToken || !recovery?.expected_generation) return;
    if (!adminPassword) {
      setErrorMsg(__("Enter the administrator password to confirm unlocking."));
      return;
    }
    setBusy(true);
    setErrorMsg(null);
    setNotice(null);
    try {
      const res = await activateRecovery(csrfToken, {
        password: adminPassword,
        expected_generation: recovery.expected_generation,
      });
      setAdminPassword('');
      setNotice(
        __("Unlocked safe mode for generation {{value1}}. Email notifications remain {{value2}} until reconfigured.", { value1: res.generation.slice(0, 12), value2: res.smtp_enabled ? __("enabled") : __("disabled") }),
      );
      await loadRecoveryStatus();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : __("Could not activate the site."));
      onApiError(err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="min-w-0 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-base font-semibold text-zinc-950">{_x("Restore & safe mode", "feature.operations")}</h3>
          <p className="mt-0.5 text-sm text-zinc-600">{__("Choose a server backup or upload a package")}{' '}<code className="text-xs">.odbackup.age</code>{' '}{__("to rebuild in a separate directory, or unlock safe mode after starting the new root.")}</p>
        </div>
        <AdminButton variant="secondary" size="sm" loading={loading} disabled={busy} onClick={() => void loadRecoveryStatus()}>{__("Refresh")}</AdminButton>
      </div>

      {loading && <p role="status" className="text-sm text-zinc-500">{__("Loading backups and recovery status…")}</p>}
      {recovery && (recovery.safe_mode ? (
        <AdminAlert tone="warning" className="min-w-0 space-y-1.5 text-xs">
          <div className="flex flex-wrap items-center gap-2 font-semibold">
            <AdminBadge tone="warning">{__("SAFE MODE")}</AdminBadge>
            <span>{__("Public pages are noindex; contact, plugins and email notifications are temporarily disabled")}</span>
          </div>
          <div className="min-w-0 break-words">{__("Site root:")}{' '}<code className="break-all font-mono">{recovery.site_root}</code></div>
          {recovery.ready_marker && (
            <div>{__("Restored files ready: {{count}}", { count: recovery.ready_marker.file_count })}</div>
          )}
        </AdminAlert>
      ) : (
        <div className="min-w-0 space-y-1 border-t border-zinc-200 pt-3 text-xs text-zinc-700">
          <div className="flex flex-wrap items-center gap-2 font-semibold">
            <AdminBadge tone="success">{__("Normal operation")}</AdminBadge>
          </div>
          <div className="min-w-0 break-words">{__("Site root:")}{' '}<code className="break-all font-mono">{recovery.site_root}</code></div>
          {recovery.ready_marker && (
            <div>{__("Restored files ready: {{count}}", { count: recovery.ready_marker.file_count })}</div>
          )}
        </div>
      ))}

      {errorMsg && <AdminAlert tone="error">{errorMsg}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      {recovery?.safe_mode && recovery.expected_generation && (
        <form onSubmit={handleActivate} className="max-w-2xl space-y-3 border-t border-amber-200 pt-4">
          <div className="text-sm font-semibold text-zinc-900">{__("Activate operation after restore")}</div>
          <div className="flex flex-wrap items-end gap-2.5">
            <label className="flex min-w-[220px] flex-1 flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Administrator password")}</span>
              <input
                type="password"
                className={ADMIN_CONTROL_CLASS}
                value={adminPassword}
                disabled={busy}
                placeholder={__("Enter the current administrator password")}
                onChange={(e) => setAdminPassword(e.target.value)}
              />
            </label>
            <AdminButton type="submit" variant="primary" disabled={locked}>{__("Unlock safe mode")}</AdminButton>
          </div>
        </form>
      )}

      <AdminSubPanel as="div" className="max-w-2xl">
      <form onSubmit={handleRestoreUploadAndRun} className="space-y-4">
        <div className="text-sm font-semibold text-zinc-900">{__("Restore from .odbackup.age package")}</div>
        <fieldset disabled={locked} className="m-0 flex flex-wrap gap-3 border-0 p-0 text-sm" aria-label={__("Backup source")}>
          <label
            className={`inline-flex cursor-pointer items-center gap-2 rounded-lg border px-3 py-2 text-sm font-medium transition-colors ${
              source === 'server'
                ? 'border-od-accent bg-od-accent-soft/50 text-zinc-950'
                : 'border-zinc-200 bg-white text-zinc-700 hover:border-zinc-300'
            }`}
          >
            <input
              type="radio"
              name="restore-source"
              value="server"
              className="h-4 w-4 shrink-0 border-zinc-300 accent-od-accent"
              checked={source === 'server'}
              onChange={() => setSource('server')}
            />
            <span>{__("Server backup")}</span>
          </label>
          <label
            className={`inline-flex cursor-pointer items-center gap-2 rounded-lg border px-3 py-2 text-sm font-medium transition-colors ${
              source === 'upload'
                ? 'border-od-accent bg-od-accent-soft/50 text-zinc-950'
                : 'border-zinc-200 bg-white text-zinc-700 hover:border-zinc-300'
            }`}
          >
            <input
              type="radio"
              name="restore-source"
              value="upload"
              className="h-4 w-4 shrink-0 border-zinc-300 accent-od-accent"
              checked={source === 'upload'}
              onChange={() => setSource('upload')}
            />
            <span>{__("Upload file")}</span>
          </label>
        </fieldset>
        {source === 'server' && (
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Choose a server backup")}</span>
            <select
              className={`${ADMIN_CONTROL_CLASS} font-normal`}
              data-testid="restore-server-artifact"
              disabled={locked || loading}
              value={artifactId}
              onChange={(event) => setArtifactId(event.target.value)}
            >
              <option value="">{__("Select a backup")}</option>
              {artifacts.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.filename} · {formatMediaDate(item.created_at)} · {formatMediaBytes(item.size_bytes)}
                </option>
              ))}
            </select>
            {!loading && !artifacts.length && (
              <span className="font-normal text-zinc-500">{__("No server backups available. Create a backup or upload a file.")}</span>
            )}
          </label>
        )}
        <div className={source === 'upload' ? 'grid gap-3 sm:grid-cols-2' : 'space-y-3'}>
          {source === 'upload' && (
            <div className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
              <span>{__("Backup file (.odbackup.age)")}</span>
              <UploadFileButton
                accept=".age,.odbackup.age"
                disabled={locked}
                buttonLabel={__("Choose backup file")}
                selectedFileName={selectedFile?.name ?? null}
                ariaLabel={__("Backup file (.odbackup.age)")}
                size="md"
                onChange={(e) => setSelectedFile(e.target.files?.[0] ?? null)}
              />
            </div>
          )}
          <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Decryption passphrase")}</span>
            <input
              type="password"
              className={`${ADMIN_CONTROL_CLASS} font-normal`}
              value={passphrase}
              disabled={locked}
              placeholder={__("Backup package passphrase")}
              onChange={(e) => setPassphrase(e.target.value)}
            />
          </label>
        </div>
        <div className="flex flex-wrap items-end gap-2.5">
          <label className="flex min-w-[220px] flex-1 flex-col gap-1 text-xs font-medium text-zinc-700">
            <span>{__("Note (optional)")}</span>
            <input
              type="text"
              className={`${ADMIN_CONTROL_CLASS} font-normal`}
              value={reason}
              disabled={locked}
              placeholder={__("Example: Test restore to a new directory")}
              onChange={(e) => setReason(e.target.value)}
            />
          </label>
          <AdminButton
            type="submit"
            variant="primary"
            loading={busy}
            disabled={locked || loading || !csrfToken || !passphrase || (source === 'server' ? !artifactId : !selectedFile)}
          >
            {busy ? __("Processing...") : __("Restore backup")}
          </AdminButton>
        </div>
        {!locked && !loading && (!csrfToken || !passphrase || (source === 'server' ? !artifactId : !selectedFile)) && (
          <p className="text-xs text-zinc-500" data-testid="restore-submit-hint">
            {source === 'server' && !artifactId
              ? __('Select a server backup and enter its decryption passphrase to enable restore.')
              : source === 'upload' && !selectedFile
                ? __('Choose an .odbackup.age file and enter its decryption passphrase to enable restore.')
                : __('Enter the decryption passphrase to enable restore.')}
          </p>
        )}
      </form>
      </AdminSubPanel>

      {activeJob && <RestoreJobResult job={activeJob} />}
    </section>
  );
};

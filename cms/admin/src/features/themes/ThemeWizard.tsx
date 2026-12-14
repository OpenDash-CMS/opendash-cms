import { useRef, useState, useEffect } from 'react';
import { __ } from '../../i18n/index.tsx';
import { ApiClientError } from '../../api/client.ts';
import { starter, starterLimit } from '../../api/themeReadiness.ts';
import type { ThemeRevisionSummary } from '../../api/themes.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { UploadFileButton } from '../../components/UploadFileButton.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { ThemeQuality } from './ThemeQuality.tsx';

interface Props {
  theme: ThemeRevisionSummary;
  version: number;
  token: string;
  refresh: () => void;
}
interface Preview {
  blueprint: unknown;
  creates: string[];
  token: string;
  expires: number;
}
export function ThemeWizard(props: Props) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <AdminButton size="sm" data-testid={'starter-' + props.theme.theme_id} onClick={() => setOpen(true)}>
        {__('Add sample content')}
      </AdminButton>
      {open && <StarterDialog {...props} close={() => setOpen(false)} />}
    </>
  );
}

function StarterDialog({ theme, version, token, refresh, close }: Props & { close: () => void }) {
  const [file, choose] = useState<File | null>(null);
  const [plan, setPlan] = useState<Preview | null>(null);
  const [message, notify] = useState('');
  const [done, finish] = useState(false);
  const [uncertain, lock] = useState(false);
  const [busy, working] = useState(false);
  const pending = useRef(false);
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const expire = () => {
    setPlan(null);
    notify(__('Preview expired. Check the file again.'));
  };
  useEffect(() => {
    if (!plan) return;
    const timer = setTimeout(expire, Math.max(0, plan.expires - Date.now()));
    return () => clearTimeout(timer);
  }, [plan]);
  const run = async () => {
    if (!file || pending.current || uncertain || done) return;
    if (plan && plan.expires <= Date.now()) {
      expire();
      return;
    }
    pending.current = true;
    working(true);
    notify('');
    setPlan(null);
    try {
      if (plan) {
        const r = await starter(theme, version, plan.blueprint, token, plan.token);
        if (!r.applied) throw Error();
        if (mounted.current) {
          finish(true);
          refresh();
        }
      } else {
        if (file.size > starterLimit) throw Error(__('The starter request exceeds 24 MiB.'));
        const blueprint = JSON.parse(
          new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer()),
        );
        if (blueprint?.blueprint_version !== 1) throw new SyntaxError();
        if (!mounted.current) return;
        const started = Date.now();
        const r = await starter(theme, version, blueprint, token);
        if (
          r.applied !== false ||
          !r.preview_token ||
          !r.expires_in_seconds ||
          r.conflicts.length ||
          !r.creates.length ||
          !r.creates.every((v) => typeof v === 'string')
        )
          throw Error(__('Invalid starter preview.'));
        if (mounted.current)
          setPlan({
            blueprint,
            creates: r.creates,
            token: r.preview_token,
            expires: started + r.expires_in_seconds * 1000,
          });
      }
    } catch (e) {
      if (!mounted.current) return;
      if (plan && (!(e instanceof ApiClientError) || !e.status || e.status >= 500)) {
        lock(true);
        refresh();
        notify(__('Import result unknown. Check existing content before starting again.'));
      } else if (e instanceof ApiClientError && e.status === 409) {
        notify(__('Content or theme changed. Check for existing items and preview again.'));
      } else
        notify(
          e instanceof SyntaxError || e instanceof TypeError
            ? __('Choose a valid UTF-8 Blueprint V1 JSON file.')
            : e instanceof Error
              ? e.message
              : __('Could not import starter content.'),
        );
    } finally {
      pending.current = false;
      if (mounted.current) working(false);
    }
  };
  const groups = new Map<string, string[]>();
  for (const path of plan?.creates ?? []) {
    const key = path.split('[')[0];
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(path);
  }
  const title = __('Add sample content');
  return (
    <ModalDialog title={title} testId="starter-dialog" busy={busy} onClose={close}>
      <ModalDialogHeader title={title} busy={busy} onClose={close} />
      <div className="space-y-4 text-sm">
        <p className="break-all">
          {theme.name} · {theme.version} · {theme.revision_id}
        </p>
        {done ? (
          <>
            <AdminAlert tone="success">
              {__('Sample content added. Check the theme and review the new pages.')}
            </AdminAlert>
            <ThemeQuality theme={theme} token={token} />
          </>
        ) : (
          <>
            <p>
              {__(
                'Optional. Choose a separate Blueprint V1 JSON file. Preview creates no content. Existing items cannot be overwritten.',
              )}
            </p>
            <UploadFileButton
              accept=".json,application/json"
              testId="starter-file"
              buttonLabel={__('Select sample data')}
              selectedFileName={file?.name}
              disabled={busy || uncertain}
              onChange={(e) => {
                choose(e.target.files?.[0] ?? null);
                setPlan(null);
                notify('');
              }}
            />
            {message && (
              <AdminAlert tone="error" role="alert">
                {message}
              </AdminAlert>
            )}
            {plan && (
              <div data-testid="starter-preview" className="space-y-2">
                <strong>
                  {__('Items to create')} · {plan.creates.length}
                </strong>
                {[...groups].map(([key, items]) => (
                  <details key={key}>
                    <summary>
                      {key} ({items.length})
                    </summary>
                    <p className="break-words">{items.join(', ')}</p>
                  </details>
                ))}
                <AdminAlert tone="warning">
                  {__('Applying this data can publish pages and change the home page immediately.')}
                </AdminAlert>
              </div>
            )}
            <AdminButton
              variant="primary"
              data-testid="starter-submit"
              disabled={!file || busy || uncertain}
              loading={busy}
              onClick={() => void run()}
            >
              {plan ? __('Confirm import') : __('Preview sample content')}
            </AdminButton>
          </>
        )}
        <AdminButton disabled={busy} onClick={close}>
          {done ? __('Close') : __('Cancel')}
        </AdminButton>
      </div>
    </ModalDialog>
  );
}

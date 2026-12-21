import React, { useEffect, useState } from 'react';
import type { CoreNoticeDto, DeploymentChannel } from '../../api/updates.ts';
import {
  ADMIN_TOOLBAR_SELECT_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { formatSiteDate } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';

interface CoreUpdateNoticeCardProps {
  core: CoreNoticeDto;
  fresh: boolean;
}

export const CoreUpdateNoticeCard: React.FC<CoreUpdateNoticeCardProps> = ({ core, fresh }) => {
  const { __ } = useI18n();
  const [channel, setChannel] = useState<DeploymentChannel>(core.deployment_channel);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setChannel(core.deployment_channel);
  }, [core.deployment_channel]);

  const channelOptions: { id: DeploymentChannel; label: string }[] = [
    { id: 'docker', label: __('Docker Compose') },
    { id: 'linux_systemd', label: __('Linux VPS (systemd)') },
    { id: 'macos', label: __('macOS') },
    { id: 'windows', label: __('Windows') },
  ];

  const commandText = core.upgrade_commands[channel] ?? '';
  const currentVersionLabel = __('Current: v{{ver}}', { ver: core.current_version });
  const latestVersionLabel = core.latest_version
    ? __('Latest: v{{ver}}', { ver: core.latest_version })
    : __('Latest version unavailable');
  const releaseNotesHref = core.release_url;
  const releasedLabel = core.released_at
    ? __('Released {{date}}', { date: formatSiteDate(core.released_at) })
    : '';

  const handleCopy = async () => {
    if (!commandText) return;
    try {
      await navigator.clipboard.writeText(commandText);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  };

  return (
    <AdminSubPanel
      as="section"
      divider={false}
      aria-labelledby="updates-core-heading"
      data-testid="updates-core-card"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h3 id="updates-core-heading" className="text-base font-semibold text-zinc-950">
              {__('OpenDash CMS')}
            </h3>
            {!fresh ? (
              <AdminBadge>{__('Status unverified')}</AdminBadge>
            ) : core.update_available ? (
              <AdminBadge tone={core.security_advisory ? 'danger' : 'warning'}>
                {core.security_advisory ? __('Security release available') : __('Update available')}
              </AdminBadge>
            ) : core.latest_version ? (
              <AdminBadge tone="success">{__('Up to date')}</AdminBadge>
            ) : (
              <AdminBadge tone="neutral">{__('Status unverified')}</AdminBadge>
            )}
          </div>
          <p className="text-xs text-zinc-600">
            <span className="font-mono">{currentVersionLabel}</span>
            {' · '}
            <span className="font-mono">{latestVersionLabel}</span>
            {releasedLabel ? ' · ' : ''}
            {releasedLabel}
          </p>
        </div>
        {releaseNotesHref && (
          <a
            href={releaseNotesHref}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('Release notes')}
          </a>
        )}
      </div>

      {fresh && core.update_available && (
        <>
          {' '}
          <AdminAlert tone="info" className="mt-3 text-xs">
            {__(
              'OpenDash Core binaries are never overwritten from the web dashboard. Run the upgrade command below on your VPS, Docker host, or desktop machine.',
            )}
          </AdminAlert>
          {core.changelog_highlights.length > 0 && (
            <ul className="mt-3 list-disc space-y-1 pl-5 text-xs text-zinc-700">
              {core.changelog_highlights.map((note, idx) => (
                <li key={idx}>{note}</li>
              ))}
            </ul>
          )}
          <div className="mt-4 space-y-2 border-t border-zinc-200 pt-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label htmlFor="updates-channel-select" className="text-xs font-medium text-zinc-700">
                {__('Deployment channel command')}
              </label>
              <div className="flex flex-wrap items-center gap-2">
                <select
                  id="updates-channel-select"
                  className={ADMIN_TOOLBAR_SELECT_CLASS}
                  value={channel}
                  data-testid="updates-channel-select"
                  onChange={(e) => setChannel(e.target.value as DeploymentChannel)}
                >
                  {channelOptions.map((opt) => {
                    const optionText = opt.label;
                    return (
                      <option key={opt.id} value={opt.id}>
                        {optionText}
                      </option>
                    );
                  })}
                </select>
                <AdminButton
                  variant="secondary"
                  size="sm"
                  disabled={!commandText}
                  onClick={() => void handleCopy()}
                  data-testid="updates-copy-cmd-btn"
                >
                  {copied ? __('Copied') : __('Copy command')}
                </AdminButton>
              </div>
            </div>
            <pre
              className="overflow-x-auto rounded-md border border-zinc-200 bg-white px-3 py-2 font-mono text-xs text-zinc-900"
              data-testid="updates-upgrade-command"
            >
              <code>{commandText}</code>
            </pre>
          </div>
        </>
      )}
    </AdminSubPanel>
  );
};

import { useUpdateSummary, invalidateUpdatesSummaryCache, startUpdateNotices } from '../features/updates/UpdatesNoticeBanners.tsx';
import { updateCount } from '../api/updates.ts';
import { metadataLabel } from '../i18n/metadata.ts';
import {
  formatCmsVersionTag,
  getCachedSiteContext,
  getSiteContextSnapshot,
  subscribeSiteContext,
} from '../api/dashboard.ts';
import React, { useEffect, useLayoutEffect, useState } from 'react';
import { useI18n } from '../i18n/index.tsx';
import type { AuthUser } from '../types.ts';
import type { OwnedContentTypeWithSettings } from '../api/content.ts';
import type { PluginAdminPageItem } from '../api/plugins.ts';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { AuthPanel } from './AuthPanel.tsx';
import {
  AdminNoticeSlots,
  AdminShellBadgeSlots,
  useAdminUiSlots,
} from '../features/extensions/AdminShellSlots.tsx';
import { GuestAuthCard, MandatoryTwoFactorBanner, SignedInResetGuardCard } from '../features/users/AuthSecurityForms.tsx';
import { ActivityBellButton } from './ActivityBellButton.tsx';
import { AdminShellProvider } from './AdminShellContext.tsx';
import { AdminCommandPalette } from './AdminCommandPalette.tsx';
import { resolveShellHeaderMeta } from './AdminBreadcrumbs.tsx';
import { AdminUnsavedPopover } from './AdminUnsavedPopover.tsx';
import {
  isPlainLeftClick, isRouteAllowed, isViewAllowed, parseAdminRoute, parseAdminView,
  type AdminView, type ParsedRoute,
} from './router.ts';
export {
  isRouteAllowed,
  isViewAllowed,
  parseAdminRoute,
  parseAdminView,
  type AdminView,
  type ParsedRoute,
};
import {
  buildMenuTree, NavIcon, resolveActiveParentId, resolveSelectedNavHash,
  type NavigationGroup, type OptionsPageMenuItem,
} from './AdminShellMenu.tsx';

interface AdminShellProps {
  user: AuthUser | null;
  setupRequired?: boolean; passwordResetAvailable?: boolean; totpSetupRequired?: boolean;
  mfaChallengeToken?: string | null; setupEmail?: string; authUsername: string; authPassword: string;
  csrfToken?: string | null; siteInstanceId?: string; onApiError?: (error: unknown, fallback: string) => void;
  statusMessage: string; isError: boolean; statusErrorCode?: string | null; onDismissStatus?: () => void;
  isProcessing: boolean; onUsernameChange: (value: string) => void; onPasswordChange: (value: string) => void;
  onSetupEmailChange?: (value: string) => void; onVerify2fa?: (code: string) => Promise<void>; onCancel2fa?: () => void;
  onSetup: () => void; onLogin: () => void; onLogout: () => void;
  route: ParsedRoute; routeForbidden: boolean;
  cptTypes: OwnedContentTypeWithSettings[]; cptTaxonomies?: Record<string, Array<{ key: string; label: string }>>;
  optionsPages?: OptionsPageMenuItem[]; pluginPages?: PluginAdminPageItem[];
  onNavigateHash: (hash: string) => void; hasUnsavedChanges: boolean;
  devMode?: boolean; devTheme?: string | null; devPlugins?: string[]; devSyncing?: boolean; onSyncDevManifest?: () => void;
  contentContent: React.ReactNode; schemaSettingsContent: React.ReactNode; contentStructureContent?: React.ReactNode;
  optionsPageContent?: React.ReactNode; pluginPageContent?: React.ReactNode;
  postsContent: React.ReactNode; pagesContent: React.ReactNode; patternsContent: React.ReactNode;
  mediaContent: React.ReactNode; contactContent: React.ReactNode; taxonomyContent: React.ReactNode;
  dashboardContent: React.ReactNode; pluginsContent: React.ReactNode; usersContent: React.ReactNode;
  profileContent: React.ReactNode; toolsContent: React.ReactNode; settingsContent: React.ReactNode;
  themesContent: React.ReactNode; studioContent?: React.ReactNode;
  commerceEnabled?: boolean; commerceContent?: React.ReactNode;
}

export const AdminShell: React.FC<AdminShellProps> = ({
  user, setupRequired = false, passwordResetAvailable = false, totpSetupRequired = false,
  mfaChallengeToken = null, setupEmail = '', authUsername, authPassword,
  csrfToken = null, siteInstanceId = 'default-site', onApiError,
  statusMessage, isError, statusErrorCode, onDismissStatus, isProcessing,
  onUsernameChange, onPasswordChange, onSetupEmailChange, onSetup, onLogin, onLogout,
  onVerify2fa, onCancel2fa,
  route, routeForbidden, cptTypes, cptTaxonomies, optionsPages = [], pluginPages = [], onNavigateHash, hasUnsavedChanges,
  devMode = false, devTheme = null, devPlugins = [], devSyncing = false, onSyncDevManifest,
  contentContent, schemaSettingsContent, contentStructureContent, optionsPageContent, pluginPageContent,
  postsContent, pagesContent, patternsContent, mediaContent, contactContent, taxonomyContent, dashboardContent,
  pluginsContent, usersContent, profileContent, toolsContent, settingsContent, themesContent,
  studioContent, commerceEnabled = false, commerceContent,
}) => {
  const { __, _x, setSection } = useI18n();
  const [mobileOpen, setMobileOpen] = useState(false);

  const isAdmin = user?.role === 'admin';
  const noticesEnabled = isAdmin && !totpSetupRequired;
  useLayoutEffect(() => {
    if (noticesEnabled) return startUpdateNotices();
  }, [noticesEnabled, user?.id]);
  const summary = useUpdateSummary(noticesEnabled, String(user?.id) + route.rawHash);
  const updateBadge = summary ? updateCount(summary) : 0;
  useEffect(() => {
    if (!noticesEnabled) return;
    const reset = () => invalidateUpdatesSummaryCache();
    let channel: BroadcastChannel | undefined;
    try {
      if (typeof BroadcastChannel !== 'undefined') channel = new BroadcastChannel('od:inventory');
    } catch {
      // Focus and same-tab refresh remain available.
    }
    if (channel) channel.onmessage = () => window.dispatchEvent(new Event('od:inventory'));
    window.addEventListener('od:inventory', reset);
    window.addEventListener('focus', reset);
    return () => {
      channel?.close();
      window.removeEventListener('od:inventory', reset);
      window.removeEventListener('focus', reset);
    };
  }, [noticesEnabled, user?.id]);
  const menuTree = buildMenuTree(cptTypes, isAdmin, cptTaxonomies, optionsPages, pluginPages, Boolean(user?.hub_mode_enabled), commerceEnabled);
  const visibleMenu = totpSetupRequired ? [] : menuTree.filter(item => !item.adminOnly || isAdmin);
  const activeOptionsPageMeta = route.view === 'options-page' && route.typeKey
    ? optionsPages.find(page => page.page_key === route.typeKey) ?? null
    : null;
  const activePluginPage = route.view === 'plugin-page' && route.pluginId && route.pluginPageKey
    ? pluginPages.find(page => page.plugin_id === route.pluginId && page.local_key === route.pluginPageKey) ?? null
    : null;
  const activeParentId = resolveActiveParentId({ route, isAdmin, activeOptionsPageMeta, pluginPages, commerceEnabled });
  const activeParent = visibleMenu.find(m => m.id === activeParentId);
  const activeParentHasChildren = Boolean(activeParent?.children?.some(c => !c.adminOnly || isAdmin));
  const [expandedMenus, setExpandedMenus] = useState<Record<string, boolean>>(() =>
    activeParentHasChildren ? { [activeParentId]: true } : {},
  );

  useEffect(() => {
    if (!activeParentHasChildren) return;
    setExpandedMenus(prev => (prev[activeParentId] ? prev : { ...prev, [activeParentId]: true }));
  }, [activeParentId, activeParentHasChildren]);

  useEffect(() => {
    if (!mobileOpen) return;
    const originalOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    const onEscape = (event: KeyboardEvent) => { if (event.key === 'Escape') setMobileOpen(false); };
    window.addEventListener('keydown', onEscape);
    return () => {
      window.removeEventListener('keydown', onEscape);
      document.body.style.overflow = originalOverflow;
    };
  }, [mobileOpen]);

  const navigate = (hash: string) => {
    if (!user) return;
    onNavigateHash(hash);
    setMobileOpen(false);
  };

  const groupOrder: { id: string; label: string | null; match: NavigationGroup | null }[] = [
    { id: 'dashboard', label: null, match: null },
    { id: 'content', label: __("Content"), match: 'content' },
    { id: 'appearance', label: __("Appearance"), match: 'appearance' },
    { id: 'site-tools', label: __("Site Tools"), match: 'site-tools' },
    { id: 'system', label: __("System"), match: 'system' },
  ];
  const menuGroups = groupOrder
    .map(group => ({ ...group, items: visibleMenu.filter(item => (item.group ?? null) === group.match) }))
    .filter(group => group.items.length > 0);
  const activeGroupLabel = groupOrder.find(g => g.match === (activeParent?.group ?? null))?.label;
  const selectedNavHash = resolveSelectedNavHash({ route, isAdmin, activeOptionsPageMeta, commerceEnabled });
  const activeChild = activeParent?.children?.find(child => child.hash === selectedNavHash);
  const isSessionActive = Boolean(user && !totpSetupRequired);
  const uiSlots = useAdminUiSlots(
    isSessionActive,
    route.view,
    route.view === 'cpt' ? route.typeKey : undefined,
  );
  const [siteTitle, setSiteTitle] = useState(
    () => (isSessionActive ? getSiteContextSnapshot()?.site_title?.trim() : '') || 'OpenDash',
  );
  const [cmsVersion, setCmsVersion] = useState<string | null>(
    () => (isSessionActive ? getSiteContextSnapshot()?.cms_version ?? null : null),
  );
  const cmsVersionTag = formatCmsVersionTag(cmsVersion);
  useEffect(() => {
    let active = true;
    if (!isSessionActive) {
      setSiteTitle('OpenDash');
      setCmsVersion(null);
      return;
    }
    const unsub = subscribeSiteContext((snap) => {
      if (!active) return;
      setSiteTitle(snap?.site_title?.trim() || 'OpenDash');
      setCmsVersion(snap?.cms_version ?? null);
    });
    const existing = getSiteContextSnapshot();
    if (existing) {
      setSiteTitle(existing.site_title?.trim() || 'OpenDash');
      setCmsVersion(existing.cms_version ?? null);
    } else {
      void getCachedSiteContext()
        .then((settings) => {
          if (!active) return;
          setSiteTitle(settings.site_title?.trim() || 'OpenDash');
          setCmsVersion(settings.cms_version ?? null);
        })
        .catch(() => {});
    }
    return () => {
      active = false;
      unsub();
    };
  }, [isSessionActive, user?.id]);

  const { pageTitle, documentSection } = resolveShellHeaderMeta({
    route, routeForbidden, user, activeParent, activeChild, activeOptionsPageMeta, activePluginPage, activeGroupLabel, __, _x,
  });
  useEffect(() => { setSection(documentSection); }, [documentSection, setSection]);

  const isStudioView = Boolean(user && !routeForbidden && (route.view === 'studio' || route.view === 'studio-entry'));
  // PatternsPage and Studio own their own <main> landmark.
  const routeOwnsMain = Boolean(!routeForbidden && (
    route.view === 'patterns' || route.view === 'studio' || route.view === 'studio-entry'
  ));
  const PageContainerTag: 'main' | 'div' = routeOwnsMain ? 'div' : 'main';

  return (
    <AdminShellProvider cptTypes={cptTypes} onNavigateHash={navigate} authenticated={isSessionActive}>
    <div className="od-root min-h-screen">
      {!user && (
        <main id="auth-main" className="od-auth-layout flex min-h-screen items-center justify-center px-4 py-12">
          <section className="od-auth-card w-full max-w-md rounded-2xl p-7 shadow-xs sm:p-9">
            <div className="od-logo od-logo-large" aria-hidden="true">O</div>
            <div className="mt-4 text-xs font-semibold uppercase tracking-widest text-od-accent">OpenDash CMS</div>
            <GuestAuthCard route={route} setupRequired={setupRequired} passwordResetAvailable={passwordResetAvailable}
              mfaChallengeToken={mfaChallengeToken} authUsername={authUsername} authPassword={authPassword}
              setupEmail={setupEmail} statusMessage={statusMessage} isError={isError} statusErrorCode={statusErrorCode}
              onDismissStatus={onDismissStatus} isProcessing={isProcessing} onUsernameChange={onUsernameChange}
              onPasswordChange={onPasswordChange} onSetupEmailChange={onSetupEmailChange ?? (() => {})}
              onSetup={onSetup} onLogin={onLogin} onVerify2fa={onVerify2fa ?? (async () => {})}
              onCancel2fa={onCancel2fa ?? (() => {})} onNavigateGuestHash={onNavigateHash} />
          </section>
        </main>
      )}

      {studioContent && (
        <div className={isStudioView ? 'h-screen w-screen overflow-hidden bg-zinc-100' : 'hidden'} data-testid="studio-shell" aria-hidden={!isStudioView}>
          {studioContent}
        </div>
      )}

      <div className={user && !isStudioView ? 'od-layout' : 'hidden'} data-testid="admin-layout" aria-hidden={!user || isStudioView}>
        {mobileOpen && <button type="button" className="od-drawer-overlay" aria-label={__("Close menu")} onClick={() => setMobileOpen(false)} />}
        <aside id="admin-navigation" className={'od-sidebar ' + (mobileOpen ? 'od-sidebar-open' : '')} aria-label={__("Admin navigation")}>
          <a href="#/dashboard" className="od-brand flex items-center gap-2.5 px-4 py-3.5">
            <div className="od-logo" aria-hidden="true">O</div>
            <div className="min-w-0 flex-1">
              <div className="flex min-w-0 items-center gap-1.5">
                <div className="truncate text-sm font-bold tracking-tight text-zinc-950">{siteTitle}</div>
                {cmsVersionTag && (
                  <span
                    data-testid="sidebar-cms-version"
                    title={cmsVersion ? __("OpenDash CMS v{{version}}", { version: cmsVersion }) : undefined}
                    className="shrink-0 rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold leading-none text-zinc-500"
                  >
                    {cmsVersionTag}
                  </span>
                )}
              </div>
              <div className="text-[11px] text-zinc-500">{__("Content Management")}</div>
            </div>
          </a>
          <nav className="od-nav overflow-y-auto px-2.5 py-3" aria-label={__("Admin sections")}>
            <div className="flex flex-col gap-0.5">
              {menuGroups.map(group => <div key={group.id} className="od-nav-group" data-nav-group={group.id}>
                {group.label && <p className="od-nav-group-title">{metadataLabel(group, 'label', group.label)}</p>}
                {group.items.map(item => {
                  const isActiveParent = activeParentId === item.id;
                  const visibleChildren = (item.children ?? []).filter(c => !c.adminOnly || isAdmin);
                  const hasChildren = visibleChildren.length > 0;
                  const isExpanded = hasChildren && Boolean(expandedMenus[item.id]);
                  const linkClass = 'od-nav-link w-full justify-between no-underline ' + (isActiveParent ? 'od-nav-link-active' : '');
                  return (
                    <div key={item.id} className="mb-0.5">
                      {hasChildren ? (
                        <div className={linkClass}>
                          <a href={item.hash} data-menu-id={item.id} aria-current={isActiveParent ? 'page' : undefined}
                            className="flex min-w-0 flex-1 items-center gap-2 no-underline"
                            onClick={e => {
                              if (isPlainLeftClick(e)) {
                                e.preventDefault();
                                setExpandedMenus(prev => (prev[item.id] ? prev : { ...prev, [item.id]: true }));
                                navigate(item.hash);
                              }
                            }}>
                            <NavIcon name={item.icon} />
                            <span className="truncate">{metadataLabel(item, 'label', item.label)}</span>
                          </a>
                          <button type="button" aria-expanded={isExpanded} aria-controls={`od-nav-sub-${item.id}`}
                            aria-label={__("Toggle {{label}}", { label: item.label })}
                            className="ml-1 inline-flex h-10 w-10 sm:h-8 sm:w-8 shrink-0 items-center justify-center rounded text-xs font-semibold text-zinc-500 hover:bg-zinc-200/70 hover:text-zinc-900"
                            onClick={() => setExpandedMenus(prev => ({ ...prev, [item.id]: !isExpanded }))}>
                            <span aria-hidden="true">{isExpanded ? '▾' : '▸'}</span>
                          </button>
                        </div>
                      ) : (
                        <a href={item.hash} className={linkClass} data-menu-id={item.id} aria-current={isActiveParent ? 'page' : undefined}
                          onClick={e => { if (isPlainLeftClick(e)) { e.preventDefault(); navigate(item.hash); } }}>
                          <span className="flex min-w-0 items-center gap-2">
                            <NavIcon name={item.icon} />
                            <span className="truncate">{metadataLabel(item, 'label', item.label)}</span>
                          </span>
                        </a>
                      )}
                      {hasChildren && isExpanded && (
                        <div id={`od-nav-sub-${item.id}`} className="mt-0.5 ml-5 flex flex-col gap-0.5 pl-2.5">
                          {visibleChildren.map(sub => {
                            const isSubActive = selectedNavHash === sub.hash;
                            return (
                              <a key={sub.hash} href={sub.hash} aria-current={isSubActive ? 'page' : undefined}
                                onClick={e => { if (isPlainLeftClick(e)) { e.preventDefault(); navigate(sub.hash); } }}
                                className={'flex min-h-[38px] sm:min-h-[30px] items-center rounded-md px-2 py-1.5 text-xs no-underline transition-colors ' +
                                  (isSubActive ? 'bg-zinc-200/80 font-semibold text-zinc-950' : 'text-zinc-600 hover:bg-zinc-200/50 hover:text-zinc-950')}>
                                {metadataLabel(sub, 'label', sub.label)}
                                {sub.hash === '#/system/updates' && updateBadge > 0 && <span data-testid="updates-badge" className="ml-auto rounded-full bg-od-accent px-2 text-xs text-white">{updateBadge}</span>}
                              </a>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>)}
            </div>
          </nav>
          <div className="od-sidebar-bottom px-2.5 py-2">
            {user ? (
              <div className="flex items-center gap-1.5">
                <a href="#/users/profile" data-testid="sidebar-profile-link" aria-current={route.view === 'profile' ? 'page' : undefined}
                  onClick={e => { if (isPlainLeftClick(e)) { e.preventDefault(); navigate('#/users/profile'); } }}
                  className={'od-sidebar-profile flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 no-underline transition-colors ' +
                    (route.view === 'profile' ? 'bg-od-accent-soft font-semibold text-od-accent' : 'text-zinc-700 hover:bg-zinc-200/60 hover:text-zinc-950')}>
                  <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-zinc-200 text-xs font-bold uppercase text-zinc-700" aria-hidden="true">
                    {(user.username.trim().charAt(0) || 'U').toUpperCase()}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-xs font-semibold leading-tight text-zinc-900">{user.username}</span>
                    <span className="block truncate text-[11px] leading-tight text-zinc-500">
                      {isAdmin ? __("Admin") : __("Editor")} · {__("My profile")}
                    </span>
                  </span>
                </a>
                <AdminButton
                  id="auth-logout"
                  type="button"
                  variant="ghost"
                  size="sm"
                  data-testid="sidebar-auth-logout"
                  disabled={isProcessing}
                  aria-label={__("Sign out")}
                  title={__("Sign out")}
                  onClick={onLogout}
                  className="h-8 w-8 shrink-0 !px-0 text-zinc-500 hover:bg-rose-50 hover:text-rose-700"
                >
                  <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.75" className="h-4 w-4" aria-hidden="true">
                    <path strokeLinecap="round" strokeLinejoin="round" d="M13 14l4-4m0 0l-4-4m4 4H7m4 4v1a2 2 0 01-2 2H5a2 2 0 01-2-2V5a2 2 0 012-2h4a2 2 0 012 2v1" />
                  </svg>
                </AdminButton>
              </div>
            ) : (
              <div className="px-1.5 py-0.5 text-[11px]">{__("OpenDash · Admin")}</div>
            )}
            {isSessionActive && (
              <AdminShellBadgeSlots
                slots={uiSlots.shell_slots}
                position="sidebar_footer"
                onNavigateHash={navigate}
              />
            )}
          </div>
        </aside>

        <div className="od-workspace min-w-0">
          <header className="od-topbar flex flex-wrap items-center justify-between gap-2.5 px-4 py-2 sm:px-6">
            <div className="flex min-w-0 items-center gap-2.5">
              <button type="button" className="od-menu-toggle !h-10 !w-10 sm:!h-9 sm:!w-9" aria-label={__("Open menu")} aria-controls="admin-navigation" aria-expanded={mobileOpen} onClick={() => setMobileOpen(!mobileOpen)}>
                <span aria-hidden="true">☰</span>
              </button>
              <a
                href="/"
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex h-8 shrink-0 items-center gap-1 rounded-md border border-zinc-200 bg-white px-2.5 text-xs font-medium text-zinc-700 no-underline transition-colors hover:border-zinc-300 hover:bg-zinc-50 hover:text-od-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              >
                {__("View site ↗")}
              </a>
              {isSessionActive && (
                <AdminShellBadgeSlots
                  slots={uiSlots.shell_slots}
                  position="topbar_start"
                  onNavigateHash={navigate}
                />
              )}
            </div>
            <div className="od-topbar-actions flex flex-wrap items-center gap-2">
              {isSessionActive && (
                <AdminShellBadgeSlots
                  slots={uiSlots.shell_slots}
                  position="topbar_end"
                  onNavigateHash={navigate}
                />
              )}
              {devMode && (
                <div className="flex flex-wrap items-center gap-2" data-testid="dev-mode-banner">
                  <span className="inline-flex items-center rounded-md border border-amber-300 bg-amber-100 px-2 py-0.5 text-xs font-bold tracking-wide text-amber-900"
                    title={[devTheme ? `Theme: ${devTheme}` : null, devPlugins.length > 0 ? `Plugins: ${devPlugins.join(', ')}` : null].filter(Boolean).join(' · ') || undefined}>
                    {__("DEV MODE")}
                  </span>
                  {isAdmin && onSyncDevManifest && (
                    <AdminButton type="button" variant="secondary" size="sm" data-testid="dev-sync-button" disabled={devSyncing} onClick={onSyncDevManifest}
                      className="h-8 border-amber-300 text-amber-900 hover:bg-amber-50">
                      {devSyncing ? __("Syncing…") : __("Sync Dev Manifest")}
                    </AdminButton>
                  )}
                </div>
              )}
              <AdminCommandPalette enabled={Boolean(user && !totpSetupRequired)} visibleMenu={visibleMenu} cptTypes={cptTypes}
                optionsPages={optionsPages} pluginPages={pluginPages} isAdmin={isAdmin} onNavigateHash={navigate} />
              <AdminUnsavedPopover visible={Boolean(hasUnsavedChanges && user)} pageTitle={pageTitle} currentHash={route.rawHash} onNavigateHash={navigate} />
              {user && !totpSetupRequired && <ActivityBellButton userId={user.id} isAdmin={isAdmin} currentHash={route.rawHash} onNavigateHash={navigate} />}
              {user && <AuthPanel setupRequired={setupRequired} user={user} authUsername={authUsername} authPassword={authPassword}
                statusMessage={statusMessage} isError={isError} statusErrorCode={statusErrorCode} onDismissStatus={onDismissStatus}
                isProcessing={isProcessing} onUsernameChange={onUsernameChange} onPasswordChange={onPasswordChange}
                onSetup={onSetup} onLogin={onLogin} onNavigateHash={navigate} />}
            </div>
          </header>

          <PageContainerTag id="admin-main" className="od-page-container px-4 py-5 sm:px-6 sm:py-6">
            {user && totpSetupRequired && <MandatoryTwoFactorBanner onGoSecurity={() => navigate('#/users/profile?tab=security')} />}
            {isSessionActive && (
              <AdminNoticeSlots
                notices={uiSlots.notices}
                siteInstanceId={siteInstanceId}
                userId={user?.id ?? 0}
                view={route.view}
                csrfToken={csrfToken}
                onNavigateHash={navigate}
                onApiError={onApiError}
              />
            )}
            {user && routeForbidden && (
              <section className="od-admin-card border-rose-200 bg-rose-50" data-testid="rbac-forbidden" role="alert">
                <h2 className="text-lg font-semibold text-rose-900">{__("403 — Access denied")}</h2>
                <p className="mt-2 text-sm text-rose-800">{__("Your account does not have permission to access {{path}}.", { path: route.rawHash })}</p>
                <AdminButton variant="primary" className="mt-4" onClick={() => navigate('#/dashboard')}>{__("Back to dashboard")}</AdminButton>
              </section>
            )}

            {user && !routeForbidden && route.view === 'dashboard' && (
              <div className="od-dashboard space-y-6" id="dashboard-main">{dashboardContent}</div>
            )}

            {!routeForbidden && (
              <>
                <section className={user && route.view === 'posts' ? 'od-editor-panel' : 'hidden'} aria-label={__("Posts")} aria-hidden={!user || route.view !== 'posts'}>{postsContent}</section>
                <section className={user && route.view === 'pages' ? 'od-editor-panel' : 'hidden'} aria-label={__("Pages")} aria-hidden={!user || route.view !== 'pages'}>{pagesContent}</section>
                {user && route.view === 'media' && mediaContent}
                {isAdmin && route.view === 'contact' && <div className="od-admin-card min-w-0">{contactContent}</div>}
                {user && route.view === 'taxonomy' && <div className="od-admin-card min-w-0 max-w-full">{taxonomyContent}</div>}
                {isAdmin && route.view === 'themes' && (route.sub === 'themes' || route.sub === 'install' || route.sub === 'editor') && <div className="od-admin-card min-w-0">{themesContent}</div>}
                {route.view === 'patterns' && <div className={isAdmin ? 'min-w-0' : 'hidden'} aria-hidden={!isAdmin}>{patternsContent}</div>}
                <section className={user && route.view === 'cpt' ? 'od-editor-panel' : 'hidden'} aria-label={__("Custom content")} aria-hidden={!user || route.view !== 'cpt'}><div id="content-main">{contentContent}</div></section>
                {user && route.view === 'commerce' && (route.sub === 'products' ? <div className="min-w-0">{commerceContent}</div> : <div className="od-admin-card min-w-0">{commerceContent}</div>)}
                {isAdmin && route.view === 'plugins' && <div className="od-admin-card min-w-0">{pluginsContent}</div>}
                <section className={isAdmin && route.view === 'users' ? 'od-admin-card min-w-0 max-w-full overflow-x-clip' : 'hidden'} aria-label={__("Users")} aria-hidden={!isAdmin || route.view !== 'users'}>{usersContent}</section>
                {user && route.view === 'reset-password' && <SignedInResetGuardCard username={user.username} onSignOut={onLogout} onBackToDashboard={() => navigate('#/dashboard')} />}
                {user && route.view === 'profile' && <div className="od-admin-card min-w-0">{profileContent}</div>}
                {isAdmin && (route.view === 'tools' || route.view === 'system') && <div className="od-admin-card min-w-0">{toolsContent}</div>}
                {isAdmin && route.view === 'content-structure' && <div className="od-admin-card min-w-0">{contentStructureContent ?? schemaSettingsContent}</div>}
                {user && route.view === 'options-page' && <div className="od-admin-card min-w-0">{optionsPageContent}</div>}
                {user && route.view === 'plugin-page' && <div className="od-admin-card min-w-0">{pluginPageContent}</div>}
                {isAdmin && route.view === 'settings' && <div className="od-admin-card min-w-0">{route.sub === 'content-types' ? schemaSettingsContent : settingsContent}</div>}
              </>
            )}
          </PageContainerTag>
        </div>
      </div>
    </div>
    </AdminShellProvider>
  );
};

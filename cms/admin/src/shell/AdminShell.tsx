import { metadataLabel } from '../i18n/metadata.ts';
import { getSiteContext as getGeneralSettings } from '../api/dashboard.ts';
import React, { useEffect, useState } from 'react';
import { useI18n } from '../i18n/index.tsx';
import type { AuthUser } from '../types.ts';
import type { OwnedContentTypeWithSettings } from '../api/content.ts';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { AuthPanel } from './AuthPanel.tsx';
import { GuestAuthCard, MandatoryTwoFactorBanner, SignedInResetGuardCard } from '../features/users/AuthSecurityForms.tsx';
import { ActivityBellButton } from './ActivityBellButton.tsx';
import {
  isPlainLeftClick,
  isRouteAllowed,
  isViewAllowed,
  parseAdminRoute,
  parseAdminView,
  type AdminView,
  type ParsedRoute,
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
  buildMenuTree,
  getAdminSubLabel,
  getSiteToolMenuId,
  isActiveDeclaredOptionsPage,
  NavIcon,
  resolvePluginPageParentId,
  type NavigationGroup,
  type OptionsPageMenuItem,
} from './AdminShellMenu';

interface AdminShellProps {
  user: AuthUser | null;
  setupRequired?: boolean;
  passwordResetAvailable?: boolean;
  totpSetupRequired?: boolean;
  mfaChallengeToken?: string | null;
  setupEmail?: string;
  authUsername: string;
  authPassword: string;
  statusMessage: string;
  isError: boolean;
  statusErrorCode?: string | null;
  onDismissStatus?: () => void;
  isProcessing: boolean;
  onUsernameChange: (value: string) => void;
  onPasswordChange: (value: string) => void;
  onSetupEmailChange?: (value: string) => void;
  onVerify2fa?: (code: string) => Promise<void>;
  onCancel2fa?: () => void;
  onSetup: () => void;
  onLogin: () => void;
  onLogout: () => void;
  route: ParsedRoute;
  routeForbidden: boolean;
  cptTypes: OwnedContentTypeWithSettings[];
  cptTaxonomies?: Record<string, Array<{ key: string; label: string }>>;
  optionsPages?: OptionsPageMenuItem[];
  onNavigateHash: (hash: string) => void;
  hasUnsavedChanges: boolean;
  devMode?: boolean;
  devTheme?: string | null;
  devPlugins?: string[];
  devSyncing?: boolean;
  onSyncDevManifest?: () => void;
  contentContent: React.ReactNode;
  schemaSettingsContent: React.ReactNode;
  contentStructureContent?: React.ReactNode;
  optionsPageContent?: React.ReactNode;
  pluginPages?: import('../api/plugins.ts').PluginAdminPageItem[];
  pluginPageContent?: React.ReactNode;
  postsContent: React.ReactNode;
  pagesContent: React.ReactNode;
  patternsContent: React.ReactNode;
  mediaContent: React.ReactNode;
  contactContent: React.ReactNode;
  taxonomyContent: React.ReactNode;
  dashboardContent: React.ReactNode;
  pluginsContent: React.ReactNode;
  usersContent: React.ReactNode;
  profileContent: React.ReactNode;
  toolsContent: React.ReactNode;
  settingsContent: React.ReactNode;
  themesContent: React.ReactNode;
  libraryContent: React.ReactNode;
  studioContent?: React.ReactNode;
}

export const AdminShell: React.FC<AdminShellProps> = ({
  user, setupRequired = false, passwordResetAvailable = false, totpSetupRequired = false,
  mfaChallengeToken = null, setupEmail = '', authUsername, authPassword,
  statusMessage, isError, statusErrorCode, onDismissStatus, isProcessing,
  onUsernameChange, onPasswordChange, onSetupEmailChange, onSetup, onLogin, onLogout,
  onVerify2fa, onCancel2fa,
  route, routeForbidden, cptTypes, cptTaxonomies, optionsPages = [], pluginPages = [], onNavigateHash, hasUnsavedChanges,
  devMode = false, devTheme = null, devPlugins = [], devSyncing = false, onSyncDevManifest,
  contentContent, schemaSettingsContent, contentStructureContent, optionsPageContent, pluginPageContent,
  postsContent, pagesContent, patternsContent, mediaContent, contactContent, taxonomyContent, dashboardContent,
  pluginsContent, usersContent, profileContent, toolsContent, settingsContent, themesContent,
  libraryContent, studioContent,
}) => {
  const { __, _x, setSection } = useI18n();
  const [mobileOpen, setMobileOpen] = useState(false);

  const menuTree = buildMenuTree(cptTypes, user?.role === 'admin', cptTaxonomies, optionsPages, pluginPages, Boolean(user?.hub_mode_enabled));
  const visibleMenu = totpSetupRequired ? [] : menuTree.filter(item => !item.adminOnly || user?.role === 'admin');
  const activeOptionsPageMeta = route.view === 'options-page' && route.typeKey
    ? optionsPages.find(page => page.page_key === route.typeKey) ?? null
    : null;
  const activeParentId =
    resolvePluginPageParentId(route, pluginPages) ??
    getSiteToolMenuId(route) ?? (route.view === 'contact'
      ? 'contact'
      : route.view === 'cpt' && route.typeKey
        ? `cpt:${route.typeKey}`
        : route.view === 'content-structure'
          ? 'schema'
          : route.view === 'options-page'
            ? (user?.role === 'admin' && activeOptionsPageMeta?.parent_menu === 'appearance' && isActiveDeclaredOptionsPage(activeOptionsPageMeta)
              ? 'studio'
              : user?.role === 'admin' && activeOptionsPageMeta?.parent_menu === 'settings'
                ? 'settings'
                : route.typeKey ? `options:${route.typeKey}` : 'schema')
            : route.view === 'taxonomy'
              ? (route.typeKey
                ? `cpt:${route.typeKey}`
                : route.taxonomyMode === 'definitions' || (route.taxonomyKind !== 'category' && route.taxonomyKind !== 'tag')
                  ? 'schema' : 'posts')
              : route.view === 'profile'
                ? 'profile'
                : route.view === 'studio' || route.view === 'studio-entry'
                  ? 'studio'
                  : route.view === 'themes'
                    ? 'themes'
                    : route.view === 'settings' && route.sub === 'content-types'
                      ? 'schema'
                      : route.view === 'settings' && route.sub === 'contact'
                        ? 'contact'
                        : route.view);
  const activeParent = visibleMenu.find(m => m.id === activeParentId);
  const activeParentHasChildren = Boolean(
    activeParent?.children?.some(c => !c.adminOnly || user?.role === 'admin'),
  );
  const [expandedMenus, setExpandedMenus] = useState<Record<string, boolean>>(() =>
    activeParentHasChildren ? { [activeParentId]: true } : {},
  );

  useEffect(() => {
    setExpandedMenus(activeParentHasChildren ? { [activeParentId]: true } : {});
  }, [activeParentId, activeParentHasChildren]);

  useEffect(() => {
    if (!mobileOpen) return;
    const originalOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    const onEscape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setMobileOpen(false);
    };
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
  const menuGroups = groupOrder.map(group => ({
    ...group,
    items: visibleMenu.filter(item => (item.group ?? null) === group.match),
  })).filter(group => group.items.length > 0);
  const activeGroupLabel = groupOrder.find(g => g.match === (activeParent?.group ?? null))?.label;
  // Legacy deep links keep rendering their canonical feature; highlighting
  // follows the resolved route, not a potentially obsolete URL spelling.
  const selectedNavHash =
    route.view === 'content-structure' ? `#/content-structure/${route.sub}` :
    route.view === 'options-page' && route.typeKey
      ? (user?.role === 'admin' && activeOptionsPageMeta?.parent_menu === 'appearance' && isActiveDeclaredOptionsPage(activeOptionsPageMeta)
        ? `#/studio/options/custom/${encodeURIComponent(route.typeKey)}`
        : `#/options/${encodeURIComponent(route.typeKey)}`) :
    route.view === 'themes'
      ? (route.sub === 'install'
        ? '#/appearance/themes/install'
        : route.sub === 'editor'
          ? '#/appearance/themes/editor'
          : route.sub === 'library'
            ? '#/appearance/library'
            : '#/appearance/themes') :
    route.view === 'taxonomy'
      ? (route.typeKey && route.taxonomyKind
        ? `#/cpt/${encodeURIComponent(route.typeKey)}/taxonomy/${encodeURIComponent(route.taxonomyKind)}`
        : route.taxonomyMode === 'definitions' || (route.taxonomyKind !== 'category' && route.taxonomyKind !== 'tag')
          ? '#/content-structure/taxonomies' : `#/posts/${route.taxonomyKind === 'tag' ? 'tags' : 'categories'}`) :
    route.view === 'contact' ? '#/contact' :
    route.view === 'profile' ? '#/users/profile' :
    route.view === 'studio'
      ? (route.studioPanel === 'identity'
        ? '#/studio/identity'
        : route.studioPanel === 'menus'
          ? '#/studio/menus'
          : route.studioPanel === 'templates'
            ? '#/studio/templates'
            : route.studioPanel === 'options'
              ? (route.studioOptionsRoute?.kind === 'custom'
                ? `#/studio/options/custom/${encodeURIComponent(route.studioOptionsRoute.pageKey)}`
                : '#/studio/options')
              : '#/studio') :
    route.view === 'tools' ? `#/tools/${route.sub}` :
    route.view === 'settings'
      ? (route.sub === 'content-types' ? '#/content-structure/content-types' : `#/settings/${route.sub}`) :
    route.view === 'media' ? '#/media' :
    route.view === 'plugins' ? (route.sub === 'install' ? '#/plugins/install' : '#/plugins') :
    route.view === 'users' ? (route.sub === 'new' ? '#/users/new' : '#/users') :
    route.rawHash.split('?')[0];
  const activeChild = activeParent?.children?.find(child => child.hash === selectedNavHash);
  const [siteTitle, setSiteTitle] = useState('OpenDash');
  useEffect(() => { let active = true; if (user && !totpSetupRequired) void getGeneralSettings().then(settings => { if (active) setSiteTitle(settings.site_title); }).catch(() => {}); return () => { active = false; }; }, [user?.id, totpSetupRequired]);
  const pageTitle = routeForbidden
    ? __("403 Access denied")
    : route.view === 'media' ? __("Media library")
    : (route.view === 'plugins' && route.sub === 'code'
      ? getAdminSubLabel('code', __, _x)
      : activeChild?.label ?? (route.sub === 'edit' ? `${activeParent?.label ?? ''} · ${_x("Edit", "shell.edit")} #${route.entryId ?? ''}` : getAdminSubLabel(route.sub, __, _x))) ?? activeParent?.label ?? _x("Dashboard", "shell.dashboard");
  const documentSection = user ? pageTitle : __("Admin sign in");
  useEffect(() => { setSection(documentSection); }, [documentSection, setSection]);
  const breadcrumbParts = [
    __("Administration"),
    activeGroupLabel,
    activeParent?.label,
    ...(pageTitle !== activeParent?.label ? [pageTitle] : []),
  ].filter((part): part is string => Boolean(part));
  const breadcrumb = breadcrumbParts
    .filter((part, index) => index === 0 || part !== breadcrumbParts[index - 1])
    .join(' / ');
  const customCptTypes = cptTypes.filter(
    ct => ct.descriptor.key !== 'post' && ct.descriptor.key !== 'page' && ct.descriptor.key !== 'section' && ct.descriptor.key !== 'pattern',
  );
  const isStudioView = Boolean(
    user && !routeForbidden && (route.view === 'studio' || route.view === 'studio-entry'),
  );
  // PatternsPage, TemplateLibraryPage, and Studio own their own <main> landmark.
  const routeOwnsMain = Boolean(
    !routeForbidden && (
      route.view === 'patterns' ||
      route.view === 'studio' ||
      route.view === 'studio-entry' ||
      (route.view === 'themes' && route.sub === 'library')
    ),
  );
  // Keep the Builder/Editor subtree mounted through a transient 401/login cycle so
  // its quarantined, unsaved drafts survive same-account reauthentication.
  // The admin layout is hidden while logged out or inside fullscreen Studio.
  const PageContainerTag: 'main' | 'div' = routeOwnsMain ? 'div' : 'main';

  return (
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
        <div
          className={isStudioView ? 'h-screen w-screen overflow-hidden bg-zinc-100' : 'hidden'}
          data-testid="studio-shell"
          aria-hidden={!isStudioView}
        >
          {studioContent}
        </div>
      )}

      <div className={user && !isStudioView ? 'od-layout' : 'hidden'} data-testid="admin-layout" aria-hidden={!user || isStudioView}>
        {mobileOpen && <button type="button" className="od-drawer-overlay" aria-label={__("Close menu")} onClick={() => setMobileOpen(false)} />}
        <aside id="admin-navigation" className={'od-sidebar ' + (mobileOpen ? 'od-sidebar-open' : '')} aria-label={__("Admin navigation")}>
          <a href="#/dashboard" className="od-brand flex items-center gap-2.5 px-4 py-3.5">
            <div className="od-logo" aria-hidden="true">O</div>
            <div className="min-w-0">
              <div className="text-sm font-bold tracking-tight text-zinc-950">{siteTitle}</div>
              <div className="text-[11px] text-zinc-500">{__("Content Management")}</div>
            </div>
          </a>
          <nav className="od-nav overflow-y-auto px-2.5 py-3" aria-label={__("Admin sections")}>
            <div className="flex flex-col gap-0.5">
              {menuGroups.map(group => <div key={group.id} className="od-nav-group" data-nav-group={group.id}>
                {group.label && <p className="od-nav-group-title">{metadataLabel(group, 'label', group.label)}</p>}
                {group.items.map(item => {
                  const isActiveParent = activeParentId === item.id;
                  const visibleChildren = (item.children ?? []).filter(
                    c => !c.adminOnly || user?.role === 'admin',
                  );
                  const hasChildren = visibleChildren.length > 0;
                  const isExpanded = hasChildren && Boolean(expandedMenus[item.id]);
                  const linkClass = 'od-nav-link w-full justify-between no-underline ' + (isActiveParent ? 'od-nav-link-active' : '');
                  return (
                    <div key={item.id} className="mb-0.5">
                      {item.disabled ? (
                        <button
                          type="button"
                          className={linkClass}
                          data-menu-id={item.id}
                          disabled
                          title={__("Unavailable — will be enabled when the feature is complete")}
                        >
                          <span className="flex min-w-0 items-center gap-2"><NavIcon name={item.icon} /><span className="truncate">{metadataLabel(item, 'label', item.label)}</span><span className="od-nav-coming-soon">{__("Coming soon")}</span></span>
                        </button>
                      ) : hasChildren ? (
                        <div className={linkClass}>
                          <a
                            href={item.hash}
                            data-menu-id={item.id}
                            aria-current={isActiveParent ? 'page' : undefined}
                            className="flex min-w-0 flex-1 items-center gap-2 no-underline"
                            onClick={e => {
                              if (isPlainLeftClick(e)) {
                                e.preventDefault();
                                setExpandedMenus({ [item.id]: true });
                                navigate(item.hash);
                              }
                            }}
                          >
                            <NavIcon name={item.icon} />
                            <span className="truncate">{metadataLabel(item, 'label', item.label)}</span>
                          </a>
                          <button
                            type="button"
                            aria-expanded={isExpanded}
                            aria-controls={`od-nav-sub-${item.id}`}
                            aria-label={__("Toggle {{label}}", { label: item.label })}
                            className="ml-1 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded text-xs font-semibold text-zinc-500 hover:bg-zinc-200/70 hover:text-zinc-900"
                            onClick={() => setExpandedMenus(prev => ({ ...prev, [item.id]: !isExpanded }))}>
                            <span aria-hidden="true">{isExpanded ? '▾' : '▸'}</span>
                          </button>
                        </div>
                      ) : (
                        <a
                          href={item.hash}
                          className={linkClass}
                          data-menu-id={item.id}
                          aria-current={isActiveParent ? 'page' : undefined}
                          onClick={e => {
                            if (isPlainLeftClick(e)) {
                              e.preventDefault();
                              navigate(item.hash);
                            }
                          }}
                        >
                          <span className="flex min-w-0 items-center gap-2">
                            <NavIcon name={item.icon} />
                            <span className="truncate">{metadataLabel(item, 'label', item.label)}</span>
                          </span>
                        </a>
                      )}
                      {hasChildren && isExpanded && (
                        <div id={`od-nav-sub-${item.id}`} className="mt-0.5 ml-5 flex flex-col gap-0.5 border-l border-zinc-200 pl-2.5">
                          {visibleChildren.map(sub => {
                            const isSubActive = selectedNavHash === sub.hash;
                            return (
                              sub.disabled
                                ? <span key={sub.hash} className="od-nav-sub-disabled" aria-disabled="true">{__("{{label}} · Coming soon", { label: sub.label })}</span>
                                : <a key={sub.hash} href={sub.hash}
                                  onClick={e => {
                                    if (isPlainLeftClick(e)) {
                                      e.preventDefault();
                                      navigate(sub.hash);
                                    }
                                  }}
                                  aria-current={isSubActive ? 'page' : undefined}
                                  className={
                                  'flex min-h-[30px] items-center rounded-md px-2 py-1.5 text-xs no-underline transition-colors ' +
                                  (isSubActive
                                    ? 'bg-zinc-200/80 font-semibold text-zinc-950'
                                    : 'text-zinc-600 hover:bg-zinc-200/50 hover:text-zinc-950')
                                  }>{metadataLabel(sub, 'label', sub.label)}</a>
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
              <a
                href="#/users/profile"
                data-testid="sidebar-profile-link"
                aria-current={route.view === 'profile' ? 'page' : undefined}
                onClick={e => {
                  if (isPlainLeftClick(e)) {
                    e.preventDefault();
                    navigate('#/users/profile');
                  }
                }}
                className={
                  'od-sidebar-profile flex items-center gap-2.5 rounded-md px-2 py-1.5 no-underline transition-colors ' +
                  (route.view === 'profile'
                    ? 'bg-od-accent-soft font-semibold text-od-accent'
                    : 'text-zinc-700 hover:bg-zinc-200/60 hover:text-zinc-950')
                }
              >
                <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-zinc-200 text-xs font-bold uppercase text-zinc-700" aria-hidden="true">
                  {(user.username.trim().charAt(0) || 'U').toUpperCase()}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-xs font-semibold leading-tight text-zinc-900">{user.username}</span>
                  <span className="block truncate text-[11px] leading-tight text-zinc-500">
                    {user.role === 'admin' ? __("Admin") : __("Editor")} · {__("My profile")}
                  </span>
                </span>
              </a>
            ) : (
              <div className="px-1.5 py-0.5 text-[11px]">{__("OpenDash · Admin")}</div>
            )}
          </div>
        </aside>

        <div className="od-workspace min-w-0">
          <header className="od-topbar flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 sm:px-6">
            <div className="flex min-w-0 items-center gap-3">
              <button type="button" className="od-menu-toggle" aria-label={__("Open menu")} aria-controls="admin-navigation" aria-expanded={mobileOpen} onClick={() => setMobileOpen(!mobileOpen)}>
                <span aria-hidden="true">☰</span>
              </button>
              <div className="min-w-0">
                <p className="m-0 text-[11px] font-medium leading-4 text-zinc-500" data-testid="breadcrumb">
                  {breadcrumb}
                </p>
                <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-0.5">
                  <h1 className="m-0 truncate text-lg font-semibold leading-6 tracking-tight text-zinc-950">{pageTitle}</h1>
                  <a href="/" target="_blank" rel="noopener noreferrer" className="inline-flex shrink-0 items-center text-xs font-medium text-od-accent hover:underline">{__("View site ↗")}</a>
                </div>
              </div>
            </div>
            <div className="od-topbar-actions flex flex-wrap items-center gap-2.5">
              {devMode && (
                <div className="flex flex-wrap items-center gap-2" data-testid="dev-mode-banner">
                  <span
                    className="inline-flex items-center rounded-md border border-amber-300 bg-amber-100 px-2 py-0.5 text-xs font-bold tracking-wide text-amber-900"
                    title={[devTheme ? `Theme: ${devTheme}` : null, devPlugins.length > 0 ? `Plugins: ${devPlugins.join(', ')}` : null].filter(Boolean).join(' · ') || undefined}
                  >
                    {__("DEV MODE")}
                  </span>
                  {user?.role === 'admin' && onSyncDevManifest && (
                    <button
                      type="button"
                      data-testid="dev-sync-button"
                      disabled={devSyncing}
                      onClick={onSyncDevManifest}
                      className="inline-flex h-7 items-center rounded-md border border-amber-300 bg-white px-2.5 text-xs font-medium text-amber-900 transition-colors hover:bg-amber-50 disabled:opacity-50"
                    >
                      {devSyncing ? __("Syncing…") : __("Sync Dev Manifest")}
                    </button>
                  )}
                </div>
              )}
              {hasUnsavedChanges && <span className="od-unsaved-label" role="status">{__("● Unsaved changes")}</span>}
              {user && !totpSetupRequired && <ActivityBellButton userId={user.id} isAdmin={user.role === 'admin'} currentHash={route.rawHash} onNavigateHash={navigate} />}
              {user && <AuthPanel setupRequired={setupRequired} user={user} authUsername={authUsername} authPassword={authPassword}
                statusMessage={statusMessage} isError={isError} statusErrorCode={statusErrorCode} onDismissStatus={onDismissStatus}
                isProcessing={isProcessing} onUsernameChange={onUsernameChange} onPasswordChange={onPasswordChange}
                onSetup={onSetup} onLogin={onLogin} onLogout={onLogout} profileHref="#/users/profile"
                isProfileActive={route.view === 'profile'} onNavigateProfile={() => navigate('#/users/profile')} onNavigateHash={navigate} />}
            </div>
          </header>

          <PageContainerTag id="admin-main" className="od-page-container px-4 py-5 sm:px-6 sm:py-6">
            {user && totpSetupRequired && <MandatoryTwoFactorBanner onGoSecurity={() => navigate('#/users/profile?tab=security')} />}
            {user && routeForbidden && (
              <section className="od-admin-card border-rose-200 bg-rose-50" data-testid="rbac-forbidden" role="alert">
                <h2 className="text-lg font-semibold text-rose-900">{__("403 — Access denied")}</h2>
                <p className="mt-2 text-sm text-rose-800">
                  {__("Your account does not have permission to access {{path}}.", { path: route.rawHash })}
                </p>
                <AdminButton variant="primary" className="mt-4" onClick={() => navigate('#/dashboard')}>
                  {__("Back to dashboard")}
                </AdminButton>
              </section>
            )}

            {user && !routeForbidden && route.view === 'dashboard' && (
              <div className="od-dashboard space-y-6" id="dashboard-main">
                {dashboardContent}
                {customCptTypes.length > 0 && (
                  <section className="space-y-3" aria-labelledby="dashboard-cpt-heading" data-testid="dashboard-cpt-shortcuts">
                    <div>
                      <h2 id="dashboard-cpt-heading" className="text-base font-semibold text-zinc-950">{__("Custom content types")}</h2>
                      <p className="mt-0.5 text-sm text-zinc-600">{__("Shortcuts to manage active custom content types.")}</p>
                    </div>
                    <div className="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                      {customCptTypes.map(ct => (
                        <article key={ct.descriptor.key} className="flex items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-white p-4">
                          <div className="min-w-0">
                            <h3 className="truncate text-sm font-semibold text-zinc-950">{metadataLabel(ct.descriptor, 'label', ct.descriptor.label)}</h3>
                            <p className="mt-0.5 truncate text-xs text-zinc-500">/{ct.descriptor.key}</p>
                          </div>
                          <div className="flex shrink-0 items-center gap-2">
                            <a
                              href={`#/cpt/${ct.descriptor.key}`}
                              onClick={e => { e.preventDefault(); navigate(`#/cpt/${ct.descriptor.key}`); }}
                              className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-700 transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                            >
                              {__("List")}
                            </a>
                            <a
                              href={`#/cpt/${ct.descriptor.key}/new`}
                              onClick={e => { e.preventDefault(); navigate(`#/cpt/${ct.descriptor.key}/new`); }}
                              className="inline-flex h-8 items-center rounded-md bg-od-accent px-2.5 text-xs font-medium text-white transition-colors hover:bg-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
                            >
                              {__("+ New")}
                            </a>
                          </div>
                        </article>
                      ))}
                    </div>
                  </section>
                )}
              </div>
            )}

            {!routeForbidden && (
              <>
                <section className={user && route.view === 'posts' ? 'od-editor-panel' : 'hidden'} aria-label={__("Posts")} aria-hidden={!user || route.view !== 'posts'}>{postsContent}</section>
                <section className={user && route.view === 'pages' ? 'od-editor-panel' : 'hidden'} aria-label={__("Pages")} aria-hidden={!user || route.view !== 'pages'}>{pagesContent}</section>
                {user && route.view === 'media' && mediaContent}
                {user?.role === 'admin' && route.view === 'contact' && <div className="od-admin-card min-w-0">{contactContent}</div>}
                {user && route.view === 'taxonomy' && <div className="od-admin-card min-w-0 max-w-full">{taxonomyContent}</div>}
                {user?.role === 'admin' && route.view === 'themes' && (route.sub === 'themes' || route.sub === 'install' || route.sub === 'editor') && <div className="od-admin-card min-w-0">{themesContent}</div>}
                {user?.role === 'admin' && route.view === 'themes' && route.sub === 'library' && <div className="min-w-0">{libraryContent}</div>}
                {route.view === 'patterns' && (
                  <div className={user?.role === 'admin' ? 'min-w-0' : 'hidden'} aria-hidden={user?.role !== 'admin'}>
                    {patternsContent}
                  </div>
                )}

                <section className={user && route.view === 'cpt' ? 'od-editor-panel' : 'hidden'} aria-label={__("Custom content")} aria-hidden={!user || route.view !== 'cpt'}>
                  <div id="content-main">{contentContent}</div>
                </section>

                {user?.role === 'admin' && route.view === 'plugins' && <div className="od-admin-card min-w-0">{pluginsContent}</div>}
                <section className={user?.role === 'admin' && route.view === 'users' ? 'od-admin-card min-w-0 max-w-full overflow-x-clip' : 'hidden'} aria-label={__("Users")} aria-hidden={user?.role !== 'admin' || route.view !== 'users'}>
                  {usersContent}
                </section>
                {user && route.view === 'reset-password' && <SignedInResetGuardCard username={user.username} onSignOut={onLogout} onBackToDashboard={() => navigate('#/dashboard')} />}
                {user && route.view === 'profile' && <div className="od-admin-card min-w-0">{profileContent}</div>}
                {user?.role === 'admin' && route.view === 'tools' && <div className="od-admin-card min-w-0">{toolsContent}</div>}
                {user?.role === 'admin' && route.view === 'content-structure' && (
                  <div className="od-admin-card min-w-0">
                    {contentStructureContent ?? schemaSettingsContent}
                  </div>
                )}
                {user && route.view === 'options-page' && (
                  <div className="od-admin-card min-w-0">{optionsPageContent}</div>
                )}
                {user && route.view === 'plugin-page' && (
                  <div className="od-admin-card min-w-0">{pluginPageContent}</div>
                )}
                {user?.role === 'admin' && route.view === 'settings' && (
                  <div className="od-admin-card min-w-0">
                    {route.sub === 'content-types' ? schemaSettingsContent : settingsContent}
                  </div>
                )}
              </>
            )}
          </PageContainerTag>
        </div>
      </div>
    </div>
  );
};

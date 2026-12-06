import { AdminConfirmProvider } from './components/AdminConfirmProvider.tsx';
import { UnfilteredHtmlProvider } from './auth/unfilteredHtmlContext.tsx';
import { useAdminDirtyNavigation } from './shell/useAdminDirtyNavigation.ts';
import React, { useState, useEffect, useRef, useCallback } from 'react';
import { I18nProvider, __, _x, useI18n } from './i18n/index.tsx';
import { getAdminI18nBootstrap } from './api/auth.ts';
import { MultilingualSettingsPage } from './features/settings/MultilingualSettingsPage.tsx';
import {
  editorIdentity, isGuestAllowedHash, isMfaChallengeOutcome, mandatoryTwoFactorTargetHash,
  normalizeEditorHash, studioIdentity,
} from './auth/authSessionHelpers.ts';
import { AuthResponse, AuthUser, PluginSummary, type Role, type UnfilteredHtmlPolicy } from './types.ts';
import {
  deriveAdminLocaleState,
  EMPTY_ADMIN_LOCALE_STATE,
  listLocales,
  type AdminLocaleState,
} from './api/locales.ts';
import * as api from './api/index.ts';
import { getHealth } from './api/client.ts';
import { syncDevManifest } from './api/themes.ts';
import { AdminShell, isRouteAllowed, parseAdminRoute, type ParsedRoute } from './shell/AdminShell.tsx';
import {
  getEffectiveContentTypeTaxonomies,
  listContentTypes,
} from './api/content.ts';
import { listTaxonomyDefinitions } from './api/taxonomy.ts';
import { listOptionsPages } from './api/optionsPages.ts';
import { ContentTypeSchemaSettings } from './features/content/ContentTypeSchemaSettings.tsx';
import { FieldGroupsWorkspace } from './features/field-groups/FieldGroupsWorkspace.tsx';
import { CustomOptionsPageView } from './features/options-pages/CustomOptionsPageView.tsx';
import { OptionsPagesListPage } from './features/options-pages/OptionsPagesListPage.tsx';
import type { OptionsPageMenuItem } from './shell/AdminShellMenu.tsx';
import { UserProfilePanel } from './features/users/UserProfilePanel.tsx';
import { GeneralSettingsPanel } from './features/system/GeneralSettingsPanel.tsx';
import { clearPermalinkDrafts, discardPermalinkDraft, PermalinkSettingsPage } from './features/settings/PermalinkSettingsPage.tsx';
import { clearReadingDrafts, discardReadingDraft, ReadingSettingsPanel } from './features/settings/ReadingSettingsPanel.tsx';
import { StudioWorkspace } from './studio/StudioWorkspace.tsx';
import { UsersPanel } from './features/users/UsersPanel.tsx';
import { OAuthAuthorizePage } from './features/users/OAuthAuthorizePage.tsx';
import { PluginsPanel } from './features/plugins/PluginsPanel.tsx';
import { buildContentWorkspaces } from './shell/ContentWorkspaces.tsx';
import { editorDraftStore } from './features/editor/EditorDraftStore.ts';

import { MediaRoute } from './shell/MediaRoute.tsx';
import { DashboardPage } from './features/dashboard/DashboardPage.tsx';
import { ThemesPanel } from './features/themes/ThemesPanel.tsx';
import { ThemeCodeEditorPage } from './features/theme-editor/ThemeCodeEditorPage.tsx';
import { SeoPanel } from './features/seo/SeoPanel.tsx';
import { ContactPanel } from './features/contact/ContactPanel.tsx';
import { SmtpSettingsPanel } from './features/contact/SmtpSettingsPanel.tsx';
import { AdminToolsOutlet } from './features/operations/AdminToolsOutlet.tsx';
import { clearRedirectsDrafts, discardRedirectsDraft } from './features/operations/redirectsDraftStore.ts';
import { useAdminPlugins } from './features/plugins/useAdminPlugins.ts';
import { PluginCodeEditor } from './features/plugins/PluginCodeEditor.tsx';
import { PluginAdminPageView } from './features/plugins/PluginAdminPageView.tsx';
import { usePluginPages } from './features/plugins/usePluginPages.ts';
import { TaxonomyPage } from './features/taxonomy/TaxonomyPage.tsx';
import { TaxonomyDefinitionsPage } from './features/taxonomy/TaxonomyDefinitionsPage.tsx';
import { PatternsPage } from './features/patterns/PatternsPage.tsx';
import { TemplateLibraryPage } from './features/library/TemplateLibraryPage.tsx';
import { CommerceOutlet, CommerceSettingsPage, useCommerceStatus } from './shell/CommerceOutlet.tsx';

const HISTORY_INDEX = '__openDashAdminHistoryIndex';

export const App: React.FC = () => (
  <I18nProvider loadBootstrap={getAdminI18nBootstrap}><AdminConfirmProvider><AppContent /></AdminConfirmProvider></I18nProvider>
);

const AppContent: React.FC = () => {
  const { __, _x } = useI18n();
  const [user, setUser] = useState<AuthUser | null>(null);
  const [authUnfilteredPolicy, setAuthUnfilteredPolicy] = useState<UnfilteredHtmlPolicy | null>(null);
  const [csrfToken, setCsrfToken] = useState<string | null>(null);
  const [statusValue, setStatusMessage] = useState<string | (() => string)>(() => () => __("Checking session status…"));
  const statusMessage = typeof statusValue === 'function' ? statusValue() : statusValue;
  const [isError, setIsError] = useState<boolean>(false);
  const [statusErrorCode, setStatusErrorCode] = useState<string | null>(null);
  const [isProcessing, setIsProcessing] = useState<boolean>(false);
  const [route, setRoute] = useState<ParsedRoute>(() => parseAdminRoute(window.location.hash, window.location.pathname));
  const [cptTypes, setCptTypes] = useState<api.OwnedContentTypeWithSettings[]>([]);
  const [cptTaxonomies, setCptTaxonomies] = useState<Record<string, Array<{ key: string; label: string }>>>({});
  const [optionsPages, setOptionsPages] = useState<OptionsPageMenuItem[]>([]);
  const { pluginPages, pluginPagesLoaded, loadPluginPages, clearPluginPages } = usePluginPages();
  const { commerceEnabled, refreshCommerceStatus } = useCommerceStatus(user);
  const [localeState, setLocaleState] = useState<AdminLocaleState>(EMPTY_ADMIN_LOCALE_STATE);
  const [selectedSchemaTypeKey, setSelectedSchemaTypeKey] = useState<string | null>(null);
  const [siteInstanceId, setSiteInstanceId] = useState<string>('default-site');
  const siteInstanceIdRef = useRef(siteInstanceId);
  siteInstanceIdRef.current = siteInstanceId;
  const [authGeneration, setAuthGeneration] = useState<number>(1);
  const dirtyNavigation = useAdminDirtyNavigation({
    editorIdentity, studioIdentity,
    getSiteInstanceId: () => siteInstanceIdRef.current,
    getUserId: () => userRef.current?.id ?? null,
    onDiscardStudio: () => { lastStudioRouteRef.current = null; setStudioResetEpoch(v => v + 1); },
    onDiscardPermalink: discardPermalinkDraft,
    onDiscardReading: discardReadingDraft,
    onDiscardTools: discardRedirectsDraft,
  });
  const { setters, evaluateRouteLeave, requestLeaveConfirmation, checkAnyDirtySync, clearAllDirty } = dirtyNavigation;
  const { content: setContentDirty, schema: markSchemaDirty, permalink: markPermalinkDirty, reading: markReadingDirty,
    settings: markSettingsDirty, tools: markToolsDirty, studio: markStudioDirty, studioTemplate: markStudioTemplateDirty,
    posts: setPostsDirty, pages: setPagesDirty, patterns: markPatternsDirty, term: markTermDirty,
    themeEditor: markThemeEditorDirty } = setters;
  const [contentRevision, setContentRevision] = useState(0);
  const acceptedHashRef = useRef(window.location.hash || '#/dashboard');
  const historyIndexRef = useRef(0);
  const undoingHistoryRef = useRef(false);
  const routeRef = useRef(route);
  routeRef.current = route;
  const userRef = useRef(user);
  userRef.current = user;
  // A response from a former authentication session may arrive after another
  // account has logged in. Only the session that issued the request may react
  // to its 401; otherwise it could log out the *new* account and lose drafts.
  const authSessionEpochRef = useRef(0);
  const isStudioRoute = route.view === 'studio' || route.view === 'studio-entry';
  const lastStudioRouteRef = useRef<ParsedRoute | null>(null);
  if (user && isStudioRoute) {
    lastStudioRouteRef.current = isRouteAllowed(route, user.role) ? route : null;
  } else if (user && lastStudioRouteRef.current && !isRouteAllowed(lastStudioRouteRef.current, user.role)) {
    lastStudioRouteRef.current = null;
  }

  // Auth inputs
  const [authUsername, setAuthUsername] = useState<string>('');
  const [authPassword, setAuthPassword] = useState<string>('');
  const [setupEmail, setSetupEmail] = useState<string>('');
  const [passwordResetAvailable, setPasswordResetAvailable] = useState<boolean>(false);
  const [mfaChallengeToken, setMfaChallengeToken] = useState<string | null>(null);
  const [totpSetupRequired, setTotpSetupRequired] = useState<boolean>(false);
  const totpSetupRequiredRef = useRef(false);
  totpSetupRequiredRef.current = totpSetupRequired;

  // Keep the Users draft when an expired session signs back in to the same account.
  const [accountContextId, setAccountContextId] = useState<number | null>(null);
  const [accountContextRole, setAccountContextRole] = useState<Role | null>(null);

  // Plugin management state (Admin only)
  const [plugins, setPlugins] = useState<PluginSummary[]>([]);
  const [selectedPluginId, setSelectedPluginId] = useState<string>('');
  const [pluginInputJson, setPluginInputJson] = useState<string>('{\n  "text": "OpenDash Plugin"\n}');
  const [pluginRunOutput, setPluginRunOutput] = useState<string>('');

  const [builderReset, setBuilderReset] = useState(0);
  const [studioResetEpoch, setStudioResetEpoch] = useState(0);
  const [themeRevision, setThemeRevision] = useState(0);
  const [setupRequired, setSetupRequired] = useState(false);
  const [devMode, setDevMode] = useState(false);
  const [devTheme, setDevTheme] = useState<string | null>(null);
  const [devPlugins, setDevPlugins] = useState<string[]>([]);
  const [devSyncing, setDevSyncing] = useState(false);
  // Retain the Builder draft across a 401 only when the same account signs back in.
  const lastAuthenticatedUserId = useRef<number | null>(null);

  // Hash routing works from /admin/ and /builder without server catch-all.
  // The existing editors stay mounted in AdminShell across route changes.
  const localeLoadSequenceRef = useRef(0);
  const refreshLocales = useCallback(async () => {
    const epoch = authSessionEpochRef.current;
    const sequence = ++localeLoadSequenceRef.current;
    const snap = await listLocales();
    if (epoch === authSessionEpochRef.current && sequence === localeLoadSequenceRef.current) {
      setLocaleState(deriveAdminLocaleState(snap));
    }
  }, []);
  const loadLocales = useCallback(async () => {
    try {
      await refreshLocales();
    } catch {
      // Non-fatal on boot; the settings pages surface explicit errors.
    }
  }, [refreshLocales]);

  const loadCptTypes = useCallback(async () => {
    try {
      const [list, definitions, pagesList] = await Promise.all([
        listContentTypes(),
        listTaxonomyDefinitions().catch(() => []),
        listOptionsPages().catch(() => []),
      ]);
      setCptTypes(list);
      setOptionsPages(pagesList.map(p => ({
        page_key: p.page_key,
        menu_label: p.menu_label,
        parent_menu: p.parent_menu,
        menu_icon: p.menu_icon,
        menu_position: p.menu_position,
        min_edit_role: p.min_edit_role,
        provider_status: p.provider_status,
        declaration_state: p.declaration_state,
      })));
      const defMap = new Map(definitions.map(def => [def.key, def]));
      const customTypes = list.filter(
        ct => ct.descriptor.key !== 'post' && ct.descriptor.key !== 'page' && ct.descriptor.key !== 'section' && ct.descriptor.key !== 'pattern',
      );
      const entries = await Promise.all(
        customTypes.map(async ct => {
          const keys = await getEffectiveContentTypeTaxonomies(ct.descriptor.key).catch(() => []);
          const items = keys
            .filter(key => defMap.get(key)?.settings?.show_in_menu !== false)
            .map(key => ({
              key,
              label: defMap.get(key)?.label ?? key,
            }));
          return [ct.descriptor.key, items] as const;
        }),
      );
      setCptTaxonomies(Object.fromEntries(entries));
    } catch {
      // Non-fatal on boot; panels handle explicit errors.
    }
  }, []);

  const applyAcceptedRoute = (hash: string) => {
    const requested = parseAdminRoute(hash, window.location.pathname);
    const next = { ...requested, rawHash: hash };
    acceptedHashRef.current = hash;
    routeRef.current = next;
    setRoute(next);
    setStatusMessage(''); setIsError(false); setStatusErrorCode(null);
    if (requested.view === 'content-structure' && requested.sub === 'content-types' && requested.typeKey) {
      setSelectedSchemaTypeKey(requested.typeKey);
    }
  };

  const mayLeave = (destination: string): boolean => {
    const evaluation = evaluateRouteLeave(routeRef.current, acceptedHashRef.current,
      parseAdminRoute(destination, window.location.pathname), destination);
    if (!evaluation) return true;
    requestLeaveConfirmation(evaluation.message, () => {
      evaluation.onApproved();
      historyIndexRef.current += 1;
      window.history.pushState({ ...(window.history.state ?? {}), [HISTORY_INDEX]: historyIndexRef.current }, '',
        window.location.pathname + window.location.search + destination);
      applyAcceptedRoute(destination);
    });
    return false;
  };

  useEffect(() => {
    const currentIndex = window.history.state?.[HISTORY_INDEX];
    historyIndexRef.current = Number.isSafeInteger(currentIndex) ? currentIndex : 0;
    window.history.replaceState({ ...(window.history.state ?? {}), [HISTORY_INDEX]: historyIndexRef.current }, '');

    const synchronize = (event?: Event) => {
      if (undoingHistoryRef.current) {
        if (window.location.hash === acceptedHashRef.current) undoingHistoryRef.current = false;
        return;
      }
      let target = normalizeEditorHash(window.location.hash || '#/dashboard');
      const requested = parseAdminRoute(target, window.location.pathname);
      if (userRef.current && requested.isLegacyContentRedirect) {
        target = userRef.current.role === 'admin' ? '#/content-structure/content-types' : '#/posts';
      } else if (requested.redirectHash) {
        target = requested.redirectHash;
      }
      if (userRef.current) {
        const lockedTarget = mandatoryTwoFactorTargetHash(
          parseAdminRoute(target, window.location.pathname),
          totpSetupRequiredRef.current,
        );
        if (lockedTarget) target = lockedTarget;
      }
      if (target === acceptedHashRef.current && event) return;
      if (!mayLeave(target)) {
        const incomingIndex = window.history.state?.[HISTORY_INDEX];
        const delta = Number.isSafeInteger(incomingIndex) ? historyIndexRef.current - incomingIndex : 0;
        if (event?.type === 'popstate' && delta !== 0) {
          undoingHistoryRef.current = true;
          window.history.go(delta);
        } else if (event?.type === 'popstate' && !Number.isSafeInteger(incomingIndex)) {
          // A direct location.hash assignment creates a new history entry
          // with null state. Undo that entry, never overwrite its destination.
          undoingHistoryRef.current = true;
          window.history.back();
        } else if (event?.type === 'hashchange') {
          undoingHistoryRef.current = true;
          window.history.back();
        } else {
          window.history.replaceState({ ...(window.history.state ?? {}), [HISTORY_INDEX]: historyIndexRef.current }, '',
            window.location.pathname + window.location.search + acceptedHashRef.current);
        }
        return;
      }
      const incomingIndex = window.history.state?.[HISTORY_INDEX];
      if (event?.type === 'popstate' && Number.isSafeInteger(incomingIndex)) {
        historyIndexRef.current = incomingIndex;
      } else if (target !== acceptedHashRef.current && event) {
        historyIndexRef.current += 1;
      }
      // Also stamp popstate entries with null state. Without this the next
      // rejected Back/Forward cannot compute the inverse history delta.
      window.history.replaceState({ ...(window.history.state ?? {}), [HISTORY_INDEX]: historyIndexRef.current }, '',
        window.location.pathname + window.location.search + target);
      applyAcceptedRoute(target);
    };
    synchronize();
    window.addEventListener('hashchange', synchronize);
    window.addEventListener('popstate', synchronize);
    return () => {
      window.removeEventListener('hashchange', synchronize);
      window.removeEventListener('popstate', synchronize);
    };
  }, [user?.role]);

  useEffect(() => {
    const guard = (event: BeforeUnloadEvent) => {
      if (!checkAnyDirtySync()) return;
      event.preventDefault();
      event.returnValue = '';
    };
    window.addEventListener('beforeunload', guard);
    return () => window.removeEventListener('beforeunload', guard);
  }, [checkAnyDirtySync]);

  const navigateHash = (hash: string) => {
    let target = normalizeEditorHash(hash);
    const parsed = parseAdminRoute(target, window.location.pathname);
    if (!userRef.current) {
      if (!isGuestAllowedHash(target, parsed.view)) return;
      const guestTarget = target;
      if (window.location.hash !== guestTarget) {
        historyIndexRef.current += 1;
        window.history.pushState({ ...(window.history.state ?? {}), [HISTORY_INDEX]: historyIndexRef.current }, '',
          window.location.pathname + window.location.search + guestTarget);
      }
      applyAcceptedRoute(guestTarget);
      return;
    }
    if (parsed.redirectHash) target = parsed.redirectHash;
    const lockedTarget = mandatoryTwoFactorTargetHash(parseAdminRoute(target, window.location.pathname), totpSetupRequiredRef.current);
    if (lockedTarget) target = lockedTarget;
    if (!mayLeave(target)) return;
    if (window.location.hash !== target) {
      historyIndexRef.current += 1;
      window.history.pushState({ ...(window.history.state ?? {}), [HISTORY_INDEX]: historyIndexRef.current }, '',
        window.location.pathname + window.location.search + target);
    }
    applyAcceptedRoute(target);
  };

  const setStatus = (msg: string | (() => string), error: boolean = false, code: string | null = null) => {
    setStatusMessage(() => msg);
    setIsError(error);
    setStatusErrorCode(error ? code : null);
  };
  const clearStatus = useCallback(() => { setStatusMessage(''); setIsError(false); setStatusErrorCode(null); }, []);

  const clearSignedInIdentity = useCallback(() => {
    setUser(null); setAuthUnfilteredPolicy(null); setCsrfToken(null);
    setTotpSetupRequired(false); setMfaChallengeToken(null);
  }, []);

  const handleApiError = useCallback((err: unknown, fallback: string) => {
    const is401 = err instanceof api.ApiClientError && err.status === 401;
    const code = err instanceof api.ApiClientError ? (err.errorCode ?? null) : null;
    const msg = err instanceof Error ? err.message : fallback;
    setStatus(msg, true, code);
    if (is401) {
      authSessionEpochRef.current += 1;
      editorDraftStore.quarantineAll();
      clearSignedInIdentity();
    }
  }, [clearSignedInIdentity]);

  const loadPlugins = async () => {
    try {
      const list = await api.getPlugins();
      setPlugins(list);
      if (list.length > 0) setSelectedPluginId(prev => (prev && list.some(p => p.id === prev) ? prev : list[0].id));
      await loadPluginPages();
    } catch (err) { handleApiError(err, _x("Could not load plugins.", "app.plugin_list_error")); }
  };

  const isSignedOut = !user;
  useEffect(() => {
    if (!isSignedOut) return;
    const controller = new AbortController();
    void getHealth(controller.signal)
      .then(health => {
        setSetupRequired(Boolean(health.setup_required));
        setPasswordResetAvailable(Boolean(health.password_reset_available));
        setDevMode(Boolean(health.dev_mode));
        setDevTheme(health.dev_theme ?? null);
        setDevPlugins(health.dev_plugins ?? []);
      })
      .catch(() => {
        // Health check is best-effort on boot and sign-out.
      });
    return () => controller.abort();
  }, [isSignedOut]);

  const handleSyncDevManifest = async () => {
    if (!csrfToken || user?.role !== 'admin' || devSyncing) return;
    setDevSyncing(true);
    try {
      const res = await syncDevManifest(csrfToken);
      const parts: string[] = [];
      if (res.synced_theme) parts.push(`theme:${res.synced_theme}`);
      if (res.synced_plugins.length > 0) parts.push(`plugins:${res.synced_plugins.join(',')}`);
      const summary = parts.length > 0 ? parts.join(' · ') : '0';
      setStatus(() => __("Synced Dev Manifest ({{summary}}).", { summary }), false);
      setThemeRevision(v => v + 1);
      await Promise.all([loadCptTypes(), loadPlugins(), loadPluginPages()]);
    } catch (err) {
      handleApiError(err, __("Could not sync Dev Manifest."));
    } finally {
      setDevSyncing(false);
    }
  };

  const activateAuthenticatedSession = async (res: AuthResponse, source: 'boot' | 'login' | 'refresh') => {
    authSessionEpochRef.current += 1;
    const nextSiteId = res.site_instance_id ?? 'default-site';
    if (source === 'login') {
      if (nextSiteId !== siteInstanceIdRef.current) {
        editorDraftStore.clear(); clearRedirectsDrafts(); markToolsDirty(false);
        setLocaleState(EMPTY_ADMIN_LOCALE_STATE); setBuilderReset(v => v + 1);
        markStudioDirty(false); lastStudioRouteRef.current = null; markPatternsDirty(false);
      } else if (lastAuthenticatedUserId.current !== null && lastAuthenticatedUserId.current !== res.user.id) {
        editorDraftStore.clear(); clearRedirectsDrafts(); markToolsDirty(false);
        setBuilderReset(v => v + 1); markStudioDirty(false);
        lastStudioRouteRef.current = null; markPatternsDirty(false);
      } else {
        setAuthGeneration(g => g + 1);
      }
    }
    setSiteInstanceId(nextSiteId);
    lastAuthenticatedUserId.current = res.user.id;
    setAccountContextId(res.user.id);
    setAccountContextRole(res.user.role);
    setUser(res.user);
    setAuthUnfilteredPolicy(res.unfiltered_html_policy ?? null);
    setCsrfToken(res.csrf_token);
    const requires2faSetup = Boolean(res.totp_setup_required);
    totpSetupRequiredRef.current = requires2faSetup;
    setTotpSetupRequired(requires2faSetup);
    if (source === 'boot') {
      setStatus(() => __("Signed in: {{username}} ({{role}})", { username: res.user.username, role: res.user.role === "admin" ? __("Admin") : __("Editor") }));
    } else if (source === 'login') {
      setStatus(() => __("Signed in successfully."), false);
    }
    if (requires2faSetup) {
      const lockHash = '#/users/profile?tab=security';
      if (mandatoryTwoFactorTargetHash(routeRef.current, true)) {
        window.history.replaceState(window.history.state, '', window.location.pathname + window.location.search + lockHash);
        applyAcceptedRoute(lockHash);
      }
      return;
    }
    await Promise.all([loadCptTypes(), loadLocales(), loadPluginPages()]);
    if (res.user.role === 'admin') await loadPlugins();
  };

  useEffect(() => {
    (async () => {
      try {
        const auth = await api.getAuthMe();
        await activateAuthenticatedSession(auth, 'boot');
      } catch {
        setUser(null); setAuthUnfilteredPolicy(null); setCsrfToken(null); setTotpSetupRequired(false);
        setStatus(() => __("Please sign in to use the builder."));
      }
    })();
  }, []);

  const handleSetup = async () => {
    if (!authUsername || !authPassword) {
      setStatus(() => __("Enter your username and password."), true);
      return;
    }
    setIsProcessing(true);
    try {
      await api.setupAdmin(authUsername, authPassword, setupEmail);
      setSetupRequired(false);
      setSetupEmail('');
      setStatus(() => __("Administrator created. Please sign in."), false);
    } catch (err) {
      handleApiError(err, __("Administrator setup failed."));
    } finally {
      setIsProcessing(false);
    }
  };

  const handleLogin = async () => {
    if (!authUsername || !authPassword) {
      setStatus(() => __("Enter your username and password."), true);
      return;
    }
    setIsProcessing(true);
    try {
      const outcome = await api.login(authUsername, authPassword);
      if (isMfaChallengeOutcome(outcome)) {
        setMfaChallengeToken(outcome.challenge_token);
        setAuthPassword('');
        setStatus(() => __("Enter your two-factor verification code."), false);
        return;
      }
      setMfaChallengeToken(null);
      await activateAuthenticatedSession(outcome, 'login');
      setAuthPassword('');
    } catch (err) {
      handleApiError(err, __("Sign-in failed."));
    } finally {
      setIsProcessing(false);
    }
  };

  const handleVerify2fa = async (code: string) => {
    if (!mfaChallengeToken) return;
    setIsProcessing(true);
    try {
      const res = await api.verifyLogin2fa(mfaChallengeToken, code);
      setMfaChallengeToken(null);
      await activateAuthenticatedSession(res, 'login');
    } catch (err) {
      handleApiError(err, __("Sign-in failed."));
    } finally {
      setIsProcessing(false);
    }
  };

  const refreshAuthAfter2faChange = async () => {
    try {
      const auth = await api.getAuthMe();
      await activateAuthenticatedSession(auth, 'refresh');
    } catch (err) {
      handleApiError(err, __("Your session has expired."));
    }
  };

  const handleLogout = async () => {
    if (checkAnyDirtySync()) {
      requestLeaveConfirmation(__("There are unsaved changes. Signing out will discard the current draft. Continue?"),
        () => { void performLogout(); });
      return;
    }
    await performLogout();
  };
  const performLogout = async () => {
    setIsProcessing(true);
    try {
      await api.logout(csrfToken);
      authSessionEpochRef.current += 1;
      editorDraftStore.clear(); clearAllDirty(); clearPermalinkDrafts(); clearReadingDrafts(); clearRedirectsDrafts();
      clearSignedInIdentity();
      setLocaleState(EMPTY_ADMIN_LOCALE_STATE);
      setAuthUsername(''); setAuthPassword(''); setSetupEmail('');
      setAccountContextId(null); setAccountContextRole(null);
      setPlugins([]); clearPluginPages(); setSelectedPluginId(''); setPluginRunOutput('');
      setBuilderReset(value => value + 1); setContentRevision(previous => previous + 1);
      setContentDirty(false); markPermalinkDirty(false); markReadingDirty(false);
      markToolsDirty(false); markStudioDirty(false); lastStudioRouteRef.current = null;
      setPostsDirty(false); setPagesDirty(false); markPatternsDirty(false); markTermDirty(false);
      lastAuthenticatedUserId.current = null;
      setRoute(parseAdminRoute('#/dashboard', window.location.pathname));
      setCptTypes([]); setCptTaxonomies({}); setOptionsPages([]);
      window.history.replaceState(null, '', window.location.pathname + window.location.search + '#/dashboard');
      acceptedHashRef.current = '#/dashboard';
      setStatus(() => __("Signed out."), false);
    } catch (err) {
      handleApiError(err, __("Sign-out failed."));
    } finally {
      setIsProcessing(false);
    }
  };

  const handleOwnAccountChanged = () => {
    authSessionEpochRef.current += 1;
    editorDraftStore.quarantineAll(); clearRedirectsDrafts(); markToolsDirty(false);
    clearSignedInIdentity(); setAuthPassword('');
    setStatus(() => __("Your account session has been revoked. Please sign in again."), false);
  };
  const { handlePluginUpload, handleDisablePlugin, handleEnablePlugin, handleRunPlugin } =
    useAdminPlugins({
      csrfToken,
      selectedPluginId,
      pluginInputJson,
      setSelectedPluginId,
      setPluginRunOutput,
      setPlugins,
      setIsProcessing,
      setStatus,
      handleApiError,
      loadPlugins,
    });

  const requestEpoch = authSessionEpochRef.current;
  const requestActorId = user?.id;
  const scopedTaxonomyApiError = (error: unknown, fallback: string) => {
    // Detached taxonomy/CPT requests may resolve after another account has
    // authenticated. A stale 401 must never revoke that newer session.
    if (requestActorId === undefined || userRef.current?.id !== requestActorId
      || authSessionEpochRef.current !== requestEpoch) return;
    handleApiError(error, fallback);
  };

  const scopedLocaleRefresh = async () => {
    if (requestActorId === undefined || userRef.current?.id !== requestActorId
      || authSessionEpochRef.current !== requestEpoch) return;
    await refreshLocales();
  };

  if (route.view === 'oauth-authorize' && user && accountContextRole === 'admin') {
    return (
      <OAuthAuthorizePage
        csrfToken={csrfToken}
        rawHash={route.rawHash}
        onBackToDashboard={() => navigateHash('#/dashboard')}
      />
    );
  }

  return (
    <UnfilteredHtmlProvider userRole={user?.role ?? null} authPolicy={authUnfilteredPolicy}>
    {dirtyNavigation.dirtyLeaveDialogNode}
    <AdminShell
      setupRequired={setupRequired} passwordResetAvailable={passwordResetAvailable}
      totpSetupRequired={totpSetupRequired} mfaChallengeToken={mfaChallengeToken}
      setupEmail={setupEmail} user={user} authUsername={authUsername} authPassword={authPassword}
      statusMessage={statusMessage} isError={isError} statusErrorCode={statusErrorCode} onDismissStatus={clearStatus}
      isProcessing={isProcessing} onUsernameChange={setAuthUsername} onPasswordChange={setAuthPassword}
      onSetupEmailChange={setSetupEmail} onSetup={handleSetup} onLogin={handleLogin} onLogout={handleLogout}
      onVerify2fa={handleVerify2fa} onCancel2fa={() => { setMfaChallengeToken(null); clearStatus(); }}
      route={route} routeForbidden={Boolean(user && !isRouteAllowed(route, user.role))}
      cptTypes={cptTypes}
      optionsPages={optionsPages}
      pluginPages={pluginPages}
      commerceEnabled={commerceEnabled}
      commerceContent={user ? <CommerceOutlet route={route} user={user} csrfToken={csrfToken} onStatusChanged={() => { void refreshCommerceStatus(); void loadCptTypes(); }} onNavigateHash={navigateHash} onApiError={handleApiError} /> : null}
      cptTaxonomies={Object.fromEntries(Object.entries(cptTaxonomies).map(([type, terms]) => [
        type, terms.map(term => ({
          ...term, label: term.key === 'category' ? __("Categories") : term.key === 'tag' ? __("Tags") : term.label,
        })),
      ]))}
      onNavigateHash={navigateHash}
      dashboardContent={<DashboardPage csrfToken={csrfToken} onApiError={handleApiError} isAdmin={accountContextRole === 'admin'} />}
      hasUnsavedChanges={dirtyNavigation.hasAnyDirtyFlag}
      devMode={devMode}
      devTheme={devTheme}
      devPlugins={devPlugins}
      devSyncing={devSyncing}
      onSyncDevManifest={() => { void handleSyncDevManifest(); }}
      studioContent={lastStudioRouteRef.current && (!user || isRouteAllowed(lastStudioRouteRef.current, user.role)) ? <StudioWorkspace
        key={`${studioIdentity(lastStudioRouteRef.current) ?? 'studio-mode1'}:${studioResetEpoch}`}
        route={route.view === 'studio' || route.view === 'studio-entry' ? route : lastStudioRouteRef.current}
        active={(route.view === 'studio' || route.view === 'studio-entry') && isRouteAllowed(route, user?.role ?? 'editor')}
        user={user}
        siteInstanceId={siteInstanceId}
        authGeneration={authGeneration}
        csrfToken={csrfToken}
        resetToken={builderReset + studioResetEpoch}
        themeRevision={themeRevision}
        localeState={localeState}
        optionsPages={optionsPages}
        onNavigateHash={navigateHash}
        onDirtyChange={markStudioDirty}
        onNavigateTemplateScope={hash => { markStudioTemplateDirty(false); navigateHash(hash); }}
        onTemplateDirtyChange={markStudioTemplateDirty}
        onApiError={handleApiError}
        onSavedSettingsOrTheme={() => setThemeRevision(v => v + 1)}
      /> : null}
      themesContent={
        route.view === 'themes' && route.sub === 'editor'
          ? <ThemeCodeEditorPage
              themeId={route.themeId}
              csrfToken={csrfToken}
              devTheme={devTheme}
              themeRevision={themeRevision}
              onNavigateHash={navigateHash}
              onDirtyChange={markThemeEditorDirty}
              onApiError={handleApiError}
              onThemeChanged={() => setThemeRevision(value => value + 1)}
            />
          : <ThemesPanel
              mode={route.view === 'themes' && route.sub === 'install' ? 'install' : 'list'}
              csrfToken={csrfToken}
              onApiError={handleApiError}
              devTheme={devTheme}
              themeRevision={themeRevision}
              onInstalled={() => setThemeRevision(value => value + 1)}
              onActivated={() => setThemeRevision(value => value + 1)}
            />
      }
      libraryContent={<TemplateLibraryPage key={`${siteInstanceId}:${user?.id ?? 'none'}:${user?.role ?? 'none'}`}
        user={user} csrfToken={csrfToken} themeRevision={themeRevision}
        onApiError={handleApiError} onNavigateHash={navigateHash}
        onApplied={() => { setThemeRevision(v => v + 1); setBuilderReset(v => v + 1); }} />}
      schemaSettingsContent={
        <ContentTypeSchemaSettings
          user={user}
          siteInstanceId={siteInstanceId}
          selectedTypeKey={selectedSchemaTypeKey}
          onSelectTypeKey={key => {
            if (key) {
              if (routeRef.current.view === 'content-structure' && routeRef.current.sub === 'content-types') {
                navigateHash(`#/content-structure/content-types/${encodeURIComponent(key)}`);
              }
            } else {
              setSelectedSchemaTypeKey(null);
            }
          }}
          csrfToken={csrfToken}
          onApiError={scopedTaxonomyApiError}
          onContentTypesChanged={() => {
            void loadCptTypes();
          }}
          onDirtyChange={markSchemaDirty}
        />
      }
      contentStructureContent={
        route.view === 'content-structure' && route.sub === 'taxonomies' ? (
          <TaxonomyDefinitionsPage
            key={`${siteInstanceId}:${user?.id ?? 'none'}`}
            user={user}
            siteInstanceId={siteInstanceId}
            csrfToken={csrfToken}
            onApiError={scopedTaxonomyApiError}
            onNavigateHash={navigateHash}
            onDirtyChange={markTermDirty}
            onDefinitionsChanged={() => { void loadCptTypes(); }}
          />
        ) : route.view === 'content-structure' && route.sub === 'field-groups' ? (
          <FieldGroupsWorkspace
            key={`${siteInstanceId}:${user?.id ?? 'none'}`}
            selectedGroupKey={route.typeKey}
            csrfToken={csrfToken}
            onNavigateHash={navigateHash}
            onApiError={scopedTaxonomyApiError}
            onDirtyChange={markSchemaDirty}
          />
        ) : route.view === 'content-structure' && route.sub === 'options-pages' ? (
          <OptionsPagesListPage
            key={`${siteInstanceId}:${user?.id ?? 'none'}`}
            user={user}
            csrfToken={csrfToken}
            onApiError={scopedTaxonomyApiError}
            onDirtyChange={markSchemaDirty}
            onNavigateHash={navigateHash}
            onChanged={() => { void loadCptTypes(); }}
          />
        ) : undefined
      }
      optionsPageContent={route.view === 'options-page' && route.typeKey ? (
        <CustomOptionsPageView key={`${siteInstanceId}:${user?.id ?? 'none'}:${route.typeKey}`}
          pageKey={route.typeKey} user={user} siteInstanceId={siteInstanceId} csrfToken={csrfToken}
          localeState={localeState} onApiError={scopedTaxonomyApiError} onDirtyChange={markSchemaDirty} onNavigateHash={navigateHash} />
      ) : null}
      pluginPageContent={route.view === 'plugin-page' ? <PluginAdminPageView
        key={`${siteInstanceId}:${user?.id ?? 'none'}:${route.pluginId ?? ''}:${route.pluginPageKey ?? ''}`}
        pluginId={route.pluginId} pageKey={route.pluginPageKey} pluginPages={pluginPages} pagesLoaded={pluginPagesLoaded}
        csrfToken={csrfToken} onNavigateHash={navigateHash}
        onUnauthorized={() => handleApiError(new api.ApiClientError(401, __("Please sign in to use the builder.")), __("Please sign in to use the builder."))} /> : null}
      profileContent={
        <UserProfilePanel onDirtyChange={setters.profile}
          csrfToken={csrfToken}
          initialTab={route.tab}
          totpSetupRequired={totpSetupRequired}
          onApiError={handleApiError}
          onProfileUpdated={prof => {
            setUser(prev => (prev ? { ...prev, username: prof.username, email: prof.email ?? null } : prev));
          }}
          onTwoFactorChanged={refreshAuthAfter2faChange}
        />
      }
      toolsContent={
        <AdminToolsOutlet
          sub={route.sub}
          user={user}
          siteInstanceId={siteInstanceId}
          csrfToken={csrfToken}
          onApiError={handleApiError}
          scopedTaxonomyApiError={scopedTaxonomyApiError}
          onToolsDirtyChange={markToolsDirty}
          onNavigateHash={navigateHash}
          onPackagesChanged={() => { setThemeRevision(v => v + 1); void Promise.all([loadCptTypes(), loadPlugins(), loadPluginPages()]); }}
        />
      }
      settingsContent={route.sub === 'general'
        ? <GeneralSettingsPanel key={`general:${requestEpoch}`} csrfToken={csrfToken} localeState={localeState} onLocalesChanged={scopedLocaleRefresh} onDirtyChange={markSettingsDirty} onApiError={(error) => scopedTaxonomyApiError(error, __("Site settings failed."))} />
        : route.sub === 'multilingual'
          ? <MultilingualSettingsPage onDirtyChange={markSettingsDirty} key={`multilingual:${requestEpoch}`} csrfToken={csrfToken} localeState={localeState} onLocalesChanged={scopedLocaleRefresh} onApiError={(error) => scopedTaxonomyApiError(error, __("Site settings failed."))} />
        : route.sub === 'permalinks'
          ? <PermalinkSettingsPage key={`${siteInstanceId}:${user?.id ?? 'guest'}`}
              user={user} siteInstanceId={siteInstanceId} csrfToken={csrfToken}
              onApiError={(error) => scopedTaxonomyApiError(error, __("Permalink settings failed."))}
              onDirtyChange={markPermalinkDirty} />
        : route.sub === 'reading'
          ? <ReadingSettingsPanel key={`${siteInstanceId}:${user?.id ?? 'guest'}`}
              user={user} siteInstanceId={siteInstanceId} csrfToken={csrfToken} localeState={localeState}
              onApiError={(error) => scopedTaxonomyApiError(error, __("Reading settings failed."))}
              onDirtyChange={markReadingDirty} />
        : route.sub === 'seo'
          ? <SeoPanel csrfToken={csrfToken} localeState={localeState} onDirtyChange={markSettingsDirty} onApiError={(error) => handleApiError(error, __("Homepage SEO failed."))} />
          : route.sub === 'smtp'
            ? <SmtpSettingsPanel onDirtyChange={markSettingsDirty} csrfToken={csrfToken} onApiError={(error) => handleApiError(error, __("Email settings failed."))} />
            : route.sub === 'commerce'
              ? <CommerceSettingsPage csrfToken={csrfToken} onStatusChanged={() => { void refreshCommerceStatus(); void loadCptTypes(); }} onApiError={handleApiError} />
              : null}
      contactContent={
        <ContactPanel onDirtyChange={setters.contact}
          csrfToken={csrfToken}
          initialTab={route.view === 'contact' && route.sub === 'inbox' ? 'inbox' : 'forms'}
          onApiError={(error) => handleApiError(error, __("Contact form management failed."))}
        />
      }
      usersContent={accountContextRole === 'admin' && <UsersPanel onDirtyChange={setters.users}
        key={accountContextId ?? 'anonymous'}
        mode={route.view === 'users' && route.sub === 'new' ? 'new' : 'list'}
        csrfToken={csrfToken}
        currentUserId={accountContextId}
        onApiError={handleApiError}
        onOwnAccountChanged={handleOwnAccountChanged}
      />}
      pluginsContent={route.view === 'plugins' && route.sub === 'code'
        ? <PluginCodeEditor pluginId={route.pluginId} plugins={plugins} csrfToken={csrfToken} onNavigateHash={navigateHash} onDirtyChange={setters.pluginEditor} onPluginsChanged={() => void loadPlugins()} onApiError={handleApiError} />
        : <PluginsPanel onDirtyChange={setters.plugins} onNavigateHash={navigateHash} onPluginsChanged={() => { void loadPlugins(); }}
        mode={route.view === 'plugins' && route.sub === 'install' ? 'install' : 'list'}
        plugins={plugins}
        devPlugins={devPlugins}
        selectedPluginId={selectedPluginId}
        pluginInputJson={pluginInputJson}
        pluginRunOutput={pluginRunOutput}
        isProcessing={isProcessing}
        onPluginUpload={handlePluginUpload}
        onSelectPlugin={setSelectedPluginId}
        onDisablePlugin={handleDisablePlugin}
        onEnablePlugin={handleEnablePlugin}
        onPluginInputChange={setPluginInputJson}
        onRunPlugin={handleRunPlugin}
        csrfToken={csrfToken}
        onUnauthorized={() => {
          authSessionEpochRef.current += 1;
          editorDraftStore.quarantineAll();
          clearSignedInIdentity();
        }}
      />}
      {...buildContentWorkspaces({
        route,
        contentRevision,
        user,
        siteInstanceId,
        authGeneration,
        csrfToken,
        localeState,
        onApiError: handleApiError,
        onNavigateHash: navigateHash,
        onContentDirtyChange: setContentDirty,
        onPostsDirtyChange: setPostsDirty,
        onPagesDirtyChange: setPagesDirty,
      })}
      patternsContent={
        <PatternsPage key={siteInstanceId}
          route={route} user={user} csrfToken={csrfToken} onApiError={handleApiError}
          onDirtyChange={markPatternsDirty} onNavigateHash={navigateHash} />
      }
      mediaContent={<MediaRoute user={user} csrfToken={csrfToken} onApiError={handleApiError} />}
      taxonomyContent={route.taxonomyMode === 'definitions'
        ? <TaxonomyDefinitionsPage key={`${siteInstanceId}:${user?.id ?? 'none'}`}
            user={user} siteInstanceId={siteInstanceId} csrfToken={csrfToken} onApiError={scopedTaxonomyApiError}
            onNavigateHash={navigateHash} onDirtyChange={markTermDirty} onDefinitionsChanged={() => { void loadCptTypes(); }} />
        : <TaxonomyPage key={`terms-${route.typeKey ?? 'taxonomy'}-${route.taxonomyKind}-${user?.id ?? 'guest'}`}
            kind={route.taxonomyKind ?? 'category'} cptTypeKey={route.typeKey}
            routeMode={route.taxonomyMode === 'edit' ? 'edit' : 'new'}
            selectedTermId={route.taxonomyMode === 'edit' ? (route.entryId ?? null) : null}
            user={user} siteInstanceId={siteInstanceId} csrfToken={csrfToken}
            localeState={localeState}
            onApiError={scopedTaxonomyApiError} onDirtyChange={markTermDirty} onNavigateHash={navigateHash} />}
    />
    </UnfilteredHtmlProvider>
  );
};

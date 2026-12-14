import React, { useCallback, useMemo, useRef, useState } from 'react';
import { __ } from '../i18n/index.tsx';
import { ConfirmDialog } from '../components/ConfirmDialog.tsx';
import { editorDraftStore } from '../features/editor/EditorDraftStore.ts';
import type { ParsedRoute } from './AdminShell.tsx';
export type AdminDirtyKey = 'content' | 'posts' | 'pages' | 'schema' | 'permalink' | 'reading' | 'settings' | 'commerce' | 'tools' | 'studio' | 'studioTemplate' | 'patterns' | 'term' | 'contact' | 'users' | 'profile' | 'plugins' | 'themeEditor' | 'pluginEditor' | 'storeStyles' | 'themeOptions';
const EMPTY_DIRTY: Record<AdminDirtyKey, boolean> = {
  content: false,
  posts: false,
  pages: false,
  schema: false,
  permalink: false,
  reading: false,
  settings: false,
  commerce: false,
  tools: false,
  studio: false,
  studioTemplate: false,
  patterns: false,
  term: false,
  contact: false,
  users: false,
  profile: false,
  plugins: false,
  themeEditor: false,
  pluginEditor: false,
  storeStyles: false,
  themeOptions: false,
};
type ThemeForm = 'storeStyles' | 'themeOptions';
export interface ThemeGuard {
  register: (form: ThemeForm, discard: () => void) => () => void;
  leave: (navigate: () => void) => void;
}
export interface LeaveEvaluation {
  message: string;
  onApproved: () => void;
}
interface PendingAction {
  message: string;
  onConfirm: () => void;
}
export interface DirtyNavigationDeps {
  editorIdentity: (route: ParsedRoute, hash: string) => string | null;
  studioIdentity: (route: ParsedRoute) => string | null;
  getSiteInstanceId: () => string;
  getUserId: () => number | null;
  onDiscardStudio: () => void;
  onDiscardPermalink: (siteId: string, userId: number) => void;
  onDiscardReading: (siteId: string, userId: number) => void;
  onDiscardTools: (siteId: string, userId: number) => void;
}
export function useAdminDirtyNavigation(deps: DirtyNavigationDeps) {
  const [dirtyMap, setDirtyMap] = useState<Record<AdminDirtyKey, boolean>>(EMPTY_DIRTY);
  const dirtyRef = useRef<Record<AdminDirtyKey, boolean>>({ ...EMPTY_DIRTY });
  const [pendingAction, setPendingAction] = useState<PendingAction | null>(null);
  const depsRef = useRef(deps);
  depsRef.current = deps;
  const markDirty = useCallback((key: AdminDirtyKey, value: boolean) => {
    dirtyRef.current[key] = value;
    setDirtyMap((prev) => (prev[key] === value ? prev : { ...prev, [key]: value }));
  }, []);
  const setters = useMemo(
    () => ({
      content: (v: boolean) => markDirty('content', v),
      posts: (v: boolean) => markDirty('posts', v),
      pages: (v: boolean) => markDirty('pages', v),
      schema: (v: boolean) => markDirty('schema', v),
      permalink: (v: boolean) => markDirty('permalink', v),
      reading: (v: boolean) => markDirty('reading', v),
      settings: (v: boolean) => markDirty('settings', v),
      commerce: (v: boolean) => markDirty('commerce', v),
      tools: (v: boolean) => markDirty('tools', v),
      studio: (v: boolean) => markDirty('studio', v),
      studioTemplate: (v: boolean) => markDirty('studioTemplate', v),
      patterns: (v: boolean) => markDirty('patterns', v),
      term: (v: boolean) => markDirty('term', v),
      contact: (v: boolean) => markDirty('contact', v),
      users: (v: boolean) => markDirty('users', v),
      profile: (v: boolean) => markDirty('profile', v),
      plugins: (v: boolean) => markDirty('plugins', v),
      themeEditor: (v: boolean) => markDirty('themeEditor', v),
      pluginEditor: (v: boolean) => markDirty('pluginEditor', v),
    }),
    [markDirty],
  );
  const clearAllDirty = useCallback(() => {
    dirtyRef.current = { ...EMPTY_DIRTY };
    setDirtyMap({ ...EMPTY_DIRTY });
  }, []);
  const hasAnyDirtyFlag = useMemo(
    () => Object.entries(dirtyMap).some(([k, v]) => k !== 'studioTemplate' && v),
    [dirtyMap],
  );
  const checkAnyDirtySync = useCallback((): boolean => {
    if (editorDraftStore.hasAnyDirty()) return true;
    return Object.values(dirtyRef.current).some(Boolean);
  }, []);
  const themeDrafts = useRef(new Map<ThemeForm, () => void>());
  const themeLeave = useCallback((): LeaveEvaluation | null => {
    const pending = new Map(themeDrafts.current);
    if (!pending.size) return null;
    const epoch = editorDraftStore.getSessionEpoch();
    const message = pending.size === 2 ? __('Discard unsaved theme options and store styles?')
      : pending.has('storeStyles') ? __('Discard unsaved store styles?') : __('Discard unsaved theme options?');
    return { message, onApproved: () => {
      if (epoch !== editorDraftStore.getSessionEpoch()) return;
      for (const [form, discard] of pending) {
        if (themeDrafts.current.get(form) !== discard) continue;
        discard();
        themeDrafts.current.delete(form);
        markDirty(form, false);
      }
    }};
  }, [markDirty]);
  const evaluateRouteLeave = useCallback(
    (current: ParsedRoute, acceptedHash: string, next: ParsedRoute, destination: string): LeaveEvaluation | null => {
      const userId = depsRef.current.getUserId();
      if (userId === null || acceptedHash === destination) return null;
      if (current.view === 'themes') {
        const decision = themeLeave();
        if (decision) return decision;
      }
      const d = dirtyRef.current;
      const siteId = depsRef.current.getSiteInstanceId();
      const currentEditor = depsRef.current.editorIdentity(current, acceptedHash);
      const nextEditor = depsRef.current.editorIdentity(next, destination);
      const leavingDirtyEditor =
        currentEditor !== null && currentEditor !== nextEditor && editorDraftStore.hasDirtyKey(currentEditor);
      const leavingQuickEditList =
        (current.view === 'posts' && current.sub === 'list' && d.posts) ||
        (current.view === 'pages' && current.sub === 'list' && d.pages) ||
        (current.view === 'cpt' && current.sub === 'list' && d.content);
      const switchingStudioTarget =
        (current.view === 'studio' || current.view === 'studio-entry') &&
        depsRef.current.studioIdentity(current) !== depsRef.current.studioIdentity(next);
      const switchingStudioTemplate =
        current.view === 'studio' &&
        next.view === 'studio' &&
        Boolean(current.studioTemplateKey) &&
        current.studioTemplateKey !== next.studioTemplateKey &&
        d.studioTemplate;
      const leavingStudio = d.studio && (switchingStudioTarget || (current.view === 'studio' && current.studioPanel === 'menus' && current.studioPanel !== next.studioPanel));
      const leavingPattern = current.view === 'patterns' && current.rawHash !== destination && d.patterns;
      const leavingSchema =
        ((current.view === 'content-structure' &&
          (current.sub === 'content-types' || current.sub === 'field-groups' || current.sub === 'options-pages')) ||
          (current.view === 'settings' && current.sub === 'content-types') ||
          current.view === 'options-page') &&
        d.schema;
      const leavingPermalinks = current.view === 'settings' && current.sub === 'permalinks' && d.permalink;
      const leavingReading = current.view === 'settings' && current.sub === 'reading' && d.reading;
      const sameSettingsSub =
        current.view === 'settings' && next.view === 'settings' && current.sub === next.sub;
      const leavingCommerce =
        ((current.view === 'settings' && current.sub === 'commerce') ||
          (current.view === 'commerce' && current.sub === 'settings')) &&
        !(next.view === 'settings' && next.sub === 'commerce') &&
        !(next.view === 'commerce' && next.sub === 'settings') &&
        d.commerce;
      const leavingSettings =
        current.view === 'settings' &&
        !sameSettingsSub &&
        (current.sub === 'general' || current.sub === 'seo' || current.sub === 'multilingual' || current.sub === 'smtp') &&
        d.settings;
      const leavingTools =
        current.view === 'tools' && (current.sub === 'redirects' || current.sub === '404-log') && d.tools;
      const leavingTerm =
        (current.view === 'taxonomy' || (current.view === 'content-structure' && current.sub === 'taxonomies')) &&
        d.term;
      const leavingContact = current.view === 'contact' && d.contact;
      const leavingUsers = current.view === 'users' && d.users;
      const leavingProfile = current.view === 'profile' && d.profile;
      const leavingPlugins = current.view === 'plugins' && current.sub !== 'code' && d.plugins;
      const leavingPluginEditor = current.view === 'plugins' && current.sub === 'code' && d.pluginEditor;
      const leavingThemeEditor = current.view === 'themes' && current.sub === 'editor' && d.themeEditor;
      const hasDirty =
        leavingDirtyEditor || leavingQuickEditList || leavingStudio || switchingStudioTemplate ||
        leavingTerm || leavingPattern || leavingSchema || leavingPermalinks || leavingReading ||
        leavingSettings || leavingCommerce || leavingTools || leavingContact || leavingUsers || leavingProfile || leavingPlugins || leavingPluginEditor || leavingThemeEditor;
      if (!hasDirty) return null;
      const message = switchingStudioTemplate
        ? __("The current template has unsaved changes. Discard them and switch targets?")
        : leavingStudio
          ? __("Studio customization has unsaved changes. Discard changes and exit?")
          : leavingTerm
            ? __("Taxonomy has unsaved changes. Leaving will discard your draft. Continue?")
            : leavingSchema || leavingPattern || leavingPermalinks || leavingReading || leavingSettings || leavingCommerce || leavingTools || leavingContact || leavingUsers || leavingProfile || leavingPlugins || leavingPluginEditor || leavingThemeEditor
              ? __("There are unsaved changes. Leaving may discard your draft. Continue?")
              : __("There are unsaved changes. Leave this screen? The draft will be kept for this session.");
      const onApproved = () => {
        if (leavingStudio) {
          depsRef.current.onDiscardStudio();
          markDirty('studio', false);
          markDirty('studioTemplate', false);
        }
        if (leavingPermalinks) {
          depsRef.current.onDiscardPermalink(siteId, userId);
          markDirty('permalink', false);
        }
        if (leavingReading) {
          depsRef.current.onDiscardReading(siteId, userId);
          markDirty('reading', false);
        }
        if (leavingTools) {
          depsRef.current.onDiscardTools(siteId, userId);
          markDirty('tools', false);
        }
        if (leavingQuickEditList) { markDirty('posts', false); markDirty('pages', false); markDirty('content', false); }
        if (switchingStudioTemplate) markDirty('studioTemplate', false);
        if (leavingSchema) markDirty('schema', false);
        if (leavingTerm) markDirty('term', false);
        if (leavingPattern) markDirty('patterns', false);
        if (leavingSettings) markDirty('settings', false);
        if (leavingCommerce) markDirty('commerce', false);
        if (leavingContact) markDirty('contact', false);
        if (leavingUsers) markDirty('users', false);
        if (leavingProfile) markDirty('profile', false);
        if (leavingPlugins) markDirty('plugins', false);
        if (leavingPluginEditor) markDirty('pluginEditor', false);
        if (leavingThemeEditor) markDirty('themeEditor', false);
      };
      return { message, onApproved };
    },
    [markDirty, themeLeave],
  );
  const requestLeaveConfirmation = useCallback((message: string, onConfirm: () => void) => {
    setPendingAction({ message, onConfirm });
  }, []);
  const themeGuard = useMemo<ThemeGuard>(() => ({
    register(form, discard) {
      themeDrafts.current.set(form, discard);
      markDirty(form, true);
      return () => {
        if (themeDrafts.current.get(form) !== discard) return;
        themeDrafts.current.delete(form);
        markDirty(form, false);
      };
    },
    leave(navigate) {
      const decision = themeLeave();
      if (!decision) return navigate();
      requestLeaveConfirmation(decision.message, () => { decision.onApproved(); navigate(); });
    },
  }), [markDirty, themeLeave, requestLeaveConfirmation]);
  const clearPendingLeave = useCallback(() => {
    setPendingAction(null);
  }, []);
  const dirtyLeaveDialogNode = React.createElement(ConfirmDialog, {
    open: pendingAction !== null,
    testId: 'unsaved-leave-dialog',
    title: __("Unsaved changes"),
    description: pendingAction?.message ?? '',
    confirmLabel: __("Leave page"),
    cancelLabel: __("Stay"),
    tone: 'danger',
    onCancel: clearPendingLeave,
    onConfirm: () => {
      const action = pendingAction;
      setPendingAction(null);
      action?.onConfirm();
    },
  });
  return {
    themeGuard,
    dirtyMap,
    dirtyRef,
    markDirty,
    setters,
    clearAllDirty,
    hasAnyDirtyFlag,
    checkAnyDirtySync,
    evaluateRouteLeave,
    requestLeaveConfirmation,
    clearPendingLeave,
    dirtyLeaveDialogNode,
  };
}

import { metadataLabel } from '../../i18n/metadata.ts';
import { displayMetadata } from '../../i18n/metadata.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import React, { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { AdminAlert, AdminButton, AdminSubPanel, AdminTabs } from '../../components/AdminPrimitives.tsx';
import { getPluginUiSchema, invokePluginAction } from '../../api/plugins.ts';
import type { PluginLifecycleConfirmation as PluginLifecycleConfirmationDto } from '../../types.ts';
import {
  CheckboxField,
  SelectField,
  TextAreaField,
  TextField,
} from '../../components/FormPrimitives.tsx';
import {
  buildDraftKey,
  InMemoryDraftStore,
  validateDeclarativeSchemaV1,
  type DeclarativeUiSchemaV1,
  type UiNode,
} from './declarativeSchema.ts';
import { PluginDataNode } from './PluginDataNode.tsx';
import { PluginNodeTabs, PluginNumberField } from './PluginUiControls.tsx';
import { PluginLifecycleConfirmation } from './PluginLifecycleConfirmation.tsx';
interface DeclarativePluginUiProps {
  pluginId: string;
  routeId?: string;
  initialScreenId?: string;
  embedded?: boolean;
  csrfToken: string | null;
  onUnauthorized: () => void;
}

const sharedDraftStore = new InMemoryDraftStore();

export const DeclarativePluginUi: React.FC<DeclarativePluginUiProps> = ({
  pluginId,
  routeId,
  initialScreenId,
  embedded = false,
  csrfToken,
  onUnauthorized,
}) => {
  const { __ } = useI18n();
  const [reloadTick, setReloadTick] = useState(0);
  const unauthorizedRef = useRef(onUnauthorized);
  unauthorizedRef.current = onUnauthorized;
  const [schema, setSchema] = useState<DeclarativeUiSchemaV1 | null>(null);
  const [activeScreenId, setActiveScreenId] = useState<string>('');
  const [loadError, setLoadError] = useState<string>('');
  const [actionResult, setActionResult] = useState<string>('');
  const [actionError, setActionError] = useState<string>('');
  const [pendingConfirmation, setPendingConfirmation] = useState<{
    actionId: string;
    confirmation: PluginLifecycleConfirmationDto;
  } | null>(null);
  const [isSubmitting, setIsSubmitting] = useState<boolean>(false);
  const [, setDraftTick] = useState<number>(0);
  const submittingRef = useRef<boolean>(false);

  useEffect(() => {
    if (!pluginId) {
      setSchema(null);
      setPendingConfirmation(null);
      return;
    }
    const controller = new AbortController();
    setSchema(null);
    setLoadError('');
    setActionResult('');
    setActionError('');
    setPendingConfirmation(null);
    getPluginUiSchema(pluginId, controller.signal, routeId)
      .then(data => {
        if (controller.signal.aborted) return;
        const validated = validateDeclarativeSchemaV1(data);
        if (validated.plugin_id !== pluginId) throw new Error(__("Invalid schema."));
        setSchema(validated);
        const preferred =
          initialScreenId && validated.screens.some(s => s.id === initialScreenId)
            ? initialScreenId
            : (validated.screens[0]?.id ?? '');
        setActiveScreenId(preferred);
      })
      .catch(err => {
        if (controller.signal.aborted) return;
        if (err instanceof ApiClientError && err.status === 401) {
          unauthorizedRef.current();
          setLoadError(__("Your session has expired (401). The draft is retained."));
          return;
        }
        setLoadError(err instanceof Error ? err.message : __("Could not load the declarative UI."));
      });
    return () => controller.abort();
  }, [pluginId, routeId, initialScreenId, reloadTick]);

  if (!pluginId) return null;
  if (loadError) {
    return <AdminAlert tone="error">{loadError} <AdminButton type="button" variant="secondary" size="sm" onClick={() => setReloadTick(n => n + 1)}>{__("Retry")}</AdminButton></AdminAlert>;
  }
  if (!schema) return <p role="status" className="mt-3 text-sm text-zinc-500">{__("Loading workspace…")}</p>;
  const displaySchema = displayMetadata(schema);
  if (schema.screens.length === 0) return <p className="mt-3 text-sm text-zinc-500">{__("This plugin does not provide a workspace.")}</p>;

  const activeScreen =
    displaySchema.screens.find(s => s.id === activeScreenId) ?? displaySchema.screens[0];

  const dispatchAction = async (actionId: string, formId: string) => {
    if (submittingRef.current) return;
    submittingRef.current = true;
    setIsSubmitting(true);
    setActionError('');
    setActionResult('');
    setPendingConfirmation(null);

    const draftKey = buildDraftKey(
      schema.plugin_id,
      activeScreen.id,
      formId,
      null,
      schema.schema_version,
    );
    const payload = sharedDraftStore.get(draftKey);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 10000);

    try {
      const data = await invokePluginAction(
        schema.plugin_id,
        actionId,
        payload,
        csrfToken,
        controller.signal,
      );
      if (data && typeof data === 'object' && 'success' in data && data.success === false) {
        throw new Error('error' in data && typeof data.error === 'string' ? data.error : __("The plugin action failed."));
      }
      setActionResult(__("Action completed."));
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 401) {
        // Keep draft in memory; never auto-resubmit after re-login.
        onUnauthorized();
        setActionError(__("Your session has expired (401). Sign in again; the draft has been retained."));
      } else if (err instanceof ApiClientError && err.confirmation) {
        setPendingConfirmation({ actionId, confirmation: err.confirmation });
      } else if (err instanceof ApiClientError) {
        const codeLabel = [403, 412, 422].includes(err.status) ? ` (${err.status})` : '';
        setActionError(`${err.message}${codeLabel}`);
      } else if (err instanceof DOMException && err.name === 'AbortError') {
        setActionError(__("The request timed out. The draft is retained."));
      } else {
        setActionError(err instanceof Error ? err.message : __("Connection error."));
      }
    } finally {
      window.clearTimeout(timer);
      submittingRef.current = false;
      setIsSubmitting(false);
    }
  };

  const renderNode = (node: UiNode, formId: string): React.ReactNode => {
    const draftKey = buildDraftKey(
      schema.plugin_id,
      activeScreen.id,
      formId,
      null,
      schema.schema_version,
    );
    const draft = sharedDraftStore.get(draftKey);

    if (node.kind === 'form') {
      const currentFormId = node.id;
      return (
        <form
          key={node.id}
          onSubmit={e => {
            e.preventDefault();
            if (node.action_id) {
              void dispatchAction(node.action_id, currentFormId);
            }
          }}
        >
          {node.label && <h4>{metadataLabel(node, 'label', node.label)}</h4>}
          {(node.children ?? []).map(child => renderNode(child, currentFormId))}
        </form>
      );
    }
    if (node.kind === 'field') {
      const ft = node.field_type ?? 'text';
      const val = draft[node.id];
      if (ft === 'number') return <PluginNumberField key={node.id} id={`plugin-${pluginId}-${activeScreen.id}-${node.id}`}
        label={node.label ?? node.id} value={val} disabled={isSubmitting || !csrfToken}
        onChange={next => { sharedDraftStore.setField(draftKey, node.id, next); setDraftTick(t => t + 1); }} />;
      if (ft === 'checkbox') {
        return (
          <CheckboxField
            key={node.id}
            id={`plugin-field-${node.id}`}
            label={node.label ?? node.id}
            disabled={isSubmitting}
            checked={Boolean(val)}
            onChange={checked => {
              sharedDraftStore.setField(draftKey, node.id, checked);
              setDraftTick(t => t + 1);
            }}
          />
        );
      }
      if (ft === 'textarea') {
        return (
          <TextAreaField
            key={node.id}
            id={`plugin-field-${node.id}`}
            label={node.label ?? node.id}
            disabled={isSubmitting}
            value={typeof val === 'string' ? val : ''}
            onChange={next => {
              sharedDraftStore.setField(draftKey, node.id, next);
              setDraftTick(t => t + 1);
            }}
          />
        );
      }
      if (ft === 'select') {
        return (
          <SelectField
            key={node.id}
            id={`plugin-field-${node.id}`}
            label={node.label ?? node.id}
            disabled={isSubmitting}
            value={typeof val === 'string' ? val : (node.options?.[0] ?? '')}
            options={(node.options ?? []).map(opt => ({ value: opt, label: opt }))}
            onChange={event => {
              sharedDraftStore.setField(draftKey, node.id, event.target.value);
              setDraftTick(t => t + 1);
            }}
          />
        );
      }
      return (
        <TextField
          key={node.id}
          id={`plugin-field-${node.id}`}
          name={`plugin-field-${node.id}`}
          label={node.label ?? node.id}
          value={typeof val === 'string' ? val : ''}
          onChange={next => {
            sharedDraftStore.setField(draftKey, node.id, next);
            setDraftTick(t => t + 1);
          }}
        />
      );
    }
    if (node.kind === 'button') {
      return (
        <AdminButton
          key={node.id}
          variant="primary"
          size="sm"
          disabled={isSubmitting || !csrfToken}
          onClick={() => {
            if (node.action_id) {
              void dispatchAction(node.action_id, formId);
            }
          }}
        >
          {isSubmitting ? __("Executing...") : (node.label ?? node.action_id ?? __("Execute"))}
        </AdminButton>
      );
    }
    if (node.kind === 'tabs') return <PluginNodeTabs key={node.id} node={node} prefix={`plugin-${pluginId}-${activeScreen.id}`}
      render={child => renderNode(child, formId)} />;
    if (node.kind === 'table' || node.kind === 'list') return <PluginDataNode key={`${pluginId}-${activeScreen.id}-${node.id}`}
      node={node} pluginId={schema.plugin_id} csrfToken={csrfToken} onUnauthorized={onUnauthorized} />;
    return null;
  };

  return (
    <AdminSubPanel as="section" divider={!embedded} aria-label={__("Declarative plugin UI")} className={embedded ? 'space-y-3' : 'mt-4 space-y-3'}>
      {!embedded && (
        <h3 className="text-sm font-semibold text-zinc-950">
          {__("Declarative UI ({{pluginId}})", { pluginId: schema.plugin_id })}
        </h3>
      )}
      {schema.screens.length > 1 && (
        <AdminTabs tabs={displaySchema.screens.map(scr => ({ id: scr.id, label: scr.title }))}
          activeId={activeScreen.id} onChange={setActiveScreenId} ariaLabel={__("Plugin screens")}
          idPrefix={`plugin-${pluginId}`} wrap />
      )}
      <div className="space-y-3">{activeScreen.nodes.map(node => renderNode(node, 'default'))}</div>
      {pendingConfirmation && (
        <div className="mt-3">
          <PluginLifecycleConfirmation
            pluginId={schema.plugin_id}
            actionId={pendingConfirmation.actionId}
            confirmation={pendingConfirmation.confirmation}
            csrfToken={csrfToken}
            onUnauthorized={onUnauthorized}
            onResolved={() => {
              setPendingConfirmation(null);
              setActionError('');
              setActionResult(__("Action completed."));
            }}
            onCancelled={result => {
              setPendingConfirmation(null);
              setActionError('');
              setActionResult(
                result ? __("Action cancelled.") : __("Confirmation cancelled. No content was changed."),
              );
            }}
            onFailed={message => {
              setPendingConfirmation(null);
              setActionError(message);
            }}
          />
        </div>
      )}
      {actionError && <AdminAlert tone="error">{actionError}</AdminAlert>}
      {actionResult && (
        <AdminAlert tone="success">{actionResult}</AdminAlert>
      )}
    </AdminSubPanel>
  );
};

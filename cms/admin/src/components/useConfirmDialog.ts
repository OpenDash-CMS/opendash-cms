import React, { useCallback, useEffect, useRef, useState } from 'react';
import { ConfirmDialog, type ConfirmDialogProps } from './ConfirmDialog.tsx';

export type ConfirmDialogOptions = Omit<
  ConfirmDialogProps,
  'open' | 'busy' | 'onCancel' | 'onConfirm'
>;

interface ActiveConfirmState {
  options: ConfirmDialogOptions;
  busy: boolean;
}

export function useConfirmDialog() {
  const [state, setState] = useState<ActiveConfirmState | null>(null);
  const resolveRef = useRef<((confirmed: boolean) => void) | null>(null);
  const rejectRef = useRef<((reason?: unknown) => void) | null>(null);
  const actionRef = useRef<(() => Promise<void> | void) | null>(null);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      actionRef.current = null;
      rejectRef.current = null;
      const pending = resolveRef.current;
      resolveRef.current = null;
      if (pending) pending(false);
    };
  }, []);

  const settleCancel = useCallback(() => {
    actionRef.current = null;
    rejectRef.current = null;
    const pending = resolveRef.current;
    resolveRef.current = null;
    if (mountedRef.current) setState(null);
    if (pending) pending(false);
  }, []);

  const confirm = useCallback((options: ConfirmDialogOptions): Promise<boolean> => {
    if (resolveRef.current) {
      actionRef.current = null;
      rejectRef.current = null;
      resolveRef.current(false);
      resolveRef.current = null;
    }
    return new Promise<boolean>((resolve) => {
      actionRef.current = null;
      resolveRef.current = resolve;
      rejectRef.current = null;
      setState({ options, busy: false });
    });
  }, []);

  const confirmAction = useCallback(
    (options: ConfirmDialogOptions, action: () => Promise<void> | void): Promise<boolean> => {
      if (resolveRef.current) {
        actionRef.current = null;
        rejectRef.current = null;
        resolveRef.current(false);
        resolveRef.current = null;
      }
      return new Promise<boolean>((resolve, reject) => {
        actionRef.current = action;
        resolveRef.current = resolve;
        rejectRef.current = reject;
        setState({ options, busy: false });
      });
    },
    [],
  );

  const handleConfirm = useCallback(async () => {
    const action = actionRef.current;
    const resolve = resolveRef.current;
    const reject = rejectRef.current;
    if (!action) {
      resolveRef.current = null;
      rejectRef.current = null;
      setState(null);
      resolve?.(true);
      return;
    }
    setState((prev) => (prev ? { ...prev, busy: true } : null));
    try {
      await action();
      actionRef.current = null;
      resolveRef.current = null;
      rejectRef.current = null;
      if (mountedRef.current) setState(null);
      resolve?.(true);
    } catch (err) {
      actionRef.current = null;
      resolveRef.current = null;
      rejectRef.current = null;
      if (mountedRef.current) setState(null);
      if (reject) reject(err);
      else resolve?.(false);
    }
  }, []);

  const confirmDialogNode = React.createElement(ConfirmDialog, {
    open: state !== null,
    title: state?.options.title ?? '',
    description: state?.options.description ?? '',
    confirmLabel: state?.options.confirmLabel ?? '',
    cancelLabel: state?.options.cancelLabel,
    tone: state?.options.tone,
    testId: state?.options.testId,
    busy: state?.busy ?? false,
    onCancel: settleCancel,
    onConfirm: () => void handleConfirm(),
  });

  return { confirm, confirmAction, confirmDialogNode };
}
